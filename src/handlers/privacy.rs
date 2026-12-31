use paperplane::filters::{callback, chat_type, command};
use paperplane::types::{CallbackQuery, ChatType, InlineKeyboardMarkup, Message};
use paperplane::{Ctx, Data, Fsm, HandlerResult, Router};
use serde::{Deserialize, Serialize};

use super::guard;
use super::states::{self, PrivacyForm};
use crate::app::App;
use crate::config::MESSAGE_CACHE_CAPACITY;
use crate::error::Result;
use crate::telegram::delivery::{Outgoing, Target};
use crate::ui::actions::PrivacyAction;
use crate::ui::keyboards::privacy;
use crate::util::time::{Timestamp, minutes};

const DISCONNECT: &str =
    "Сначала отключите бота в настройках Telegram, затем снова откройте /privacy.";
const EXPIRED: &str = "Эта кнопка больше не действует. Откройте /privacy заново.";

#[derive(Default, Serialize, Deserialize)]
struct Pending {
    message_id: i64,
    expires_at: u64,
}

impl Pending {
    fn accepts(&self, message_id: i64, now: Timestamp) -> bool {
        self.message_id == message_id && now.unix() < self.expires_at
    }
}

type Form = Fsm<PrivacyForm, Pending>;

fn own_chat(message: &Message, owner: i64) -> bool {
    guard::is_private(message)
        && message.chat.id.0 == owner
        && message.business_connection_id.is_none()
}

fn explanation(limited: bool) -> String {
    let retention = if limited {
        "до 24 часов с момента получения каждой версии сообщения"
    } else {
        "без ограничения по времени"
    };
    format!(
        "<b>Что хранит бот</b>\n\n\
<b>Ваш кеш:</b> {retention}. Лимит на все подключения — {MESSAGE_CACHE_CAPACITY} сообщений. Новые записи вытесняют старые. При отключении бота очищается кеш этого подключения, при перезапуске — весь кеш.\n\n\
<b>В памяти</b> — входящие сообщения из выбранных чатов: текст, подписи, сведения об авторе и ID вложений. Они нужны, чтобы показать вам правки и удаления. Последний ответ на команду карточек тоже хранится в памяти. При обработке медиа возможны временные файлы.\n\n\
<b>В базе</b> — ваш профиль, подключения, настройки, автоответы, служебные ID, время активности и статистика команд. Если вы вошли в аккаунт для онлайнера или карточек, в базе есть и сессия Telegram. Истории переписки там нет. Бот не создаёт профиль каждому, кто вам написал.\n\n\
<b>Кто видит сообщения?</b> Уведомления приходят вам. В админке видны пользователи и статистика команд, но не переписка. У оператора сервера есть доступ к памяти и базе.\n\n\
Очистка не затрагивает резервные копии и уже доставленные сообщения в Telegram."
    )
}

async fn send_page(
    app: &App,
    owner: i64,
    previous: Option<&Message>,
    text: &str,
    markup: InlineKeyboardMarkup,
) -> Result<i64> {
    let delivery = &app.core.delivery;
    let message_id =
        Box::pin(delivery.send_html(&Target::chat(owner), text, Outgoing::with_markup(markup)))
            .await?
            .message_id;
    if let Some(previous) = previous {
        delivery.delete_quietly(owner, previous.message_id).await;
    }
    Ok(message_id)
}

async fn menu(
    app: &App,
    owner: i64,
    previous: Option<&Message>,
    notice: Option<&str>,
) -> Result<()> {
    let limited = app.core.messages.short_retention(owner);
    let mut text = explanation(limited);
    if let Some(notice) = notice {
        text.push_str("\n\n");
        text.push_str(notice);
    }
    send_page(app, owner, previous, &text, privacy::menu(limited)).await?;
    Ok(())
}

async fn on_privacy(message: Ctx<Message>, app: Data<App>, form: Form) -> HandlerResult {
    if let Some(user) = &message.from
        && own_chat(&message, user.id.0)
    {
        if states::current(&form).await?.is_some() {
            form.clear().await?;
        }
        menu(&app, user.id.0, None, None).await?;
    }
    Ok(())
}

async fn ask(app: &App, message: &Message, form: &Form, choice: PrivacyForm) -> Result<()> {
    let (question, label) = match choice {
        PrivacyForm::Day => (
            "Ограничить кеш 24 часами? Записи старше суток исчезнут сразу. Если сообщение удалят позже, бот не сможет показать его содержимое. Чтобы запомнить настройку, бот сохранит ваш Telegram ID.",
            "Да, ограничить 24 часами",
        ),
        PrivacyForm::Standard => (
            "Снять ограничение в 24 часа? Новые записи по-прежнему будут вытеснять старые. Уже удалённые сообщения не вернутся.",
            "Да, убрать срок",
        ),
        PrivacyForm::Clear => (
            "Очистить кеш всех ваших подключений? Бот забудет сообщения, предыдущие фото профилей и последние ответы на команды карточек. Настройки сохранятся, новые сообщения снова попадут в кеш.",
            "Да, очистить кеш",
        ),
        PrivacyForm::Erase => (
            "<b>Удалить профиль и настройки?</b>\n\nБот очистит ваш кеш и удалит профиль, настройки модулей, автоответы, список ботов для карточек, сессию и статистику команд. Отменить это действие нельзя.\n\nБлокировки, временные лимиты, чужие данные, сообщения в Telegram, логи и резервные копии останутся. Чтобы отозвать доступ к аккаунту, завершите сеанс в разделе «Устройства» в Telegram.",
            "Да, удалить мои данные",
        ),
    };
    let message_id = send_page(
        app,
        message.chat.id.0,
        Some(message),
        question,
        privacy::confirm(label),
    )
    .await?;
    let expires_at = Timestamp::now().plus(minutes(5)).unix();
    form.clear().await?;
    form.update(move |pending| {
        *pending = Pending {
            message_id,
            expires_at,
        }
    })
    .await?;
    form.set(choice).await?;
    Ok(())
}

async fn apply(app: &App, owner: i64, choice: PrivacyForm) -> Result<&'static str> {
    match choice {
        PrivacyForm::Day => {
            app.set_short_retention(owner, true).await?;
            Ok("Теперь сообщения хранятся не дольше 24 часов.")
        }
        PrivacyForm::Standard => {
            app.set_short_retention(owner, false).await?;
            Ok("Ограничение по времени снято.")
        }
        PrivacyForm::Clear => {
            app.core.messages.clear_owner(owner);
            Ok("Ваш кеш очищен. Настройки не изменены.")
        }
        PrivacyForm::Erase => {
            if app.erase_owner(owner).await? {
                Ok(
                    "Ваш профиль и настройки удалены. Повторный запуск через /start создаст новый профиль.",
                )
            } else {
                Ok(DISCONNECT)
            }
        }
    }
}

async fn on_action(
    query: Ctx<CallbackQuery>,
    action: PrivacyAction,
    app: Data<App>,
    form: Form,
) -> HandlerResult {
    let owner = query.from.id.0;
    let delivery = &app.core.delivery;
    let Some(message) = guard::callback_message(&query).filter(|msg| own_chat(msg, owner)) else {
        delivery
            .answer_callback(&query.id, Some(EXPIRED), true)
            .await?;
        return Ok(());
    };
    match action {
        PrivacyAction::Menu => {
            if states::current(&form).await?.is_some() {
                form.clear().await?;
            }
            menu(&app, owner, Some(message), None).await?;
        }
        PrivacyAction::Erase if app.core.connections.has_saved_connection(owner) => {
            delivery
                .answer_callback(&query.id, Some(DISCONNECT), true)
                .await?;
            return Ok(());
        }
        PrivacyAction::Confirm => {
            let Some(choice) = states::current(&form).await? else {
                delivery
                    .answer_callback(&query.id, Some(EXPIRED), true)
                    .await?;
                return Ok(());
            };
            let pending = form.data().await?;
            if !pending.accepts(message.message_id, Timestamp::now()) {
                delivery
                    .answer_callback(&query.id, Some(EXPIRED), true)
                    .await?;
                return Ok(());
            }
            form.clear().await?;
            let notice = match apply(&app, owner, choice).await {
                Ok(notice) => notice,
                Err(error) => {
                    tracing::error!("Privacy operation failed: {error}");
                    "Не удалось применить изменения. Попробуйте ещё раз."
                }
            };
            menu(&app, owner, Some(message), Some(notice)).await?;
        }
        PrivacyAction::Clear => ask(&app, message, &form, PrivacyForm::Clear).await?,
        PrivacyAction::Erase => ask(&app, message, &form, PrivacyForm::Erase).await?,
        PrivacyAction::Day => ask(&app, message, &form, PrivacyForm::Day).await?,
        PrivacyAction::Standard => ask(&app, message, &form, PrivacyForm::Standard).await?,
    }
    guard::acknowledge(&app, &query).await?;
    Ok(())
}

pub fn router() -> Router {
    Router::new()
        .message(
            command("privacy") & chat_type(ChatType::Private),
            on_privacy,
        )
        .callback_query(callback::<PrivacyAction>(), on_action)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_current_prompt_can_be_confirmed_before_its_deadline() {
        let prompt = Pending {
            message_id: 7,
            expires_at: 300,
        };
        assert!(prompt.accepts(7, Timestamp::from_unix(299)));
        assert!(!prompt.accepts(6, Timestamp::from_unix(299)));
        assert!(!prompt.accepts(7, Timestamp::from_unix(300)));
    }
}
