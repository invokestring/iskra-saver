use paperplane::filters::{callback, chat_type};
use paperplane::types::{CallbackQuery, ChatType, Message};
use paperplane::{Ctx, Data, Fsm, HandlerResult, Router, state};
use serde::{Deserialize, Serialize};

use super::filters::is_not_command;
use super::guard;
use super::states::TimerForm;
use crate::app::App;
use crate::error::Result;
use crate::models::timer::TimerSettings;
use crate::services::timer::TimerEnable;
use crate::telegram::screen_media::ScreenMedia;
use crate::ui::actions::TimerAction;
use crate::ui::{keyboards, texts};
use crate::util::timer_name::{TimerFormat, TimerPosition};
use crate::util::{html, zone};

const MEDIA: Option<ScreenMedia> = Some(ScreenMedia::Timer);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct TimerDraft {
    timezone_input: Option<String>,
    format_key: Option<String>,
}

type Form = Fsm<TimerForm, TimerDraft>;

fn timezone_note(settings: Option<&TimerSettings>) -> String {
    let zone = settings.and_then(|settings| {
        settings
            .timezone_label
            .as_deref()
            .or(settings.timezone_id.as_deref())
    });
    match zone.filter(|zone| !zone.is_empty()) {
        None => format!(
            "\n\n<blockquote>{} Пока вы не выбрали часовой пояс, в уведомлениях указано время сервера.</blockquote>",
            texts::EMOJI_DATE
        ),
        Some(zone) => format!(
            "\n\n<blockquote>{} Часовой пояс для часов и уведомлений: <b>{}</b></blockquote>",
            texts::EMOJI_DATE,
            html::quote(zone)
        ),
    }
}

const fn enable_alert(outcome: TimerEnable) -> Option<&'static str> {
    match outcome {
        TimerEnable::NotConfigured => Some(texts::TIMER_NOT_CONFIGURED_TEXT),
        TimerEnable::NoConnection => Some(texts::TIMER_ENABLE_REQUIRES_CONNECTION_TEXT),
        TimerEnable::NoEditNameRight => Some(texts::TIMER_ENABLE_REQUIRES_RIGHTS_TEXT),
        TimerEnable::Enabled => None,
    }
}

async fn show_menu(app: &App, query: &CallbackQuery, message: &Message) -> Result<()> {
    let settings = app.features.timer.settings(query.from.id.0).await?;
    let text = format!(
        "{}{}",
        texts::TIMER_MENU_TEXT,
        timezone_note(settings.as_ref())
    );
    let markup = keyboards::timer::menu(settings.is_some_and(|settings| settings.enabled));
    app.core
        .delivery
        .replace_message(message, &text, MEDIA, Some(markup))
        .await
        .map(drop)
}

async fn on_timezone_input(message: Ctx<Message>, app: Data<App>, form: Form) -> HandlerResult {
    if !guard::admit_message(&app, &message).await? {
        return Ok(());
    }
    let chat_id = message.chat.id.0;
    let Some(input) = message
        .text
        .clone()
        .filter(|input| zone::resolve(input).is_some())
    else {
        app.core
            .delivery
            .send_screen(chat_id, texts::TIMER_INVALID_TIMEZONE_TEXT, MEDIA, None)
            .await?;
        return Ok(());
    };
    form.update(move |draft| draft.timezone_input = Some(input))
        .await?;
    let markup = Some(keyboards::timer::formats());
    app.core
        .delivery
        .send_screen(chat_id, texts::TIMER_SETUP_FORMAT_TEXT, MEDIA, markup)
        .await?;
    Ok(())
}

async fn choose_format(
    app: &App,
    message: &Message,
    form: &Form,
    format: TimerFormat,
) -> Result<()> {
    if form.data().await?.timezone_input.is_none() {
        return Ok(());
    }
    form.update(move |draft| draft.format_key = Some(format.key().to_owned()))
        .await?;
    let markup = Some(keyboards::timer::positions(format));
    app.core
        .delivery
        .replace_message(message, texts::TIMER_SETUP_POSITION_TEXT, MEDIA, markup)
        .await
        .map(drop)
}

async fn choose_position(
    app: &App,
    owner: i64,
    message: &Message,
    form: &Form,
    position: TimerPosition,
) -> Result<()> {
    let draft = form.data().await?;
    let (Some(timezone_input), Some(format_key)) = (draft.timezone_input, draft.format_key) else {
        return Ok(());
    };
    let configured = app
        .features
        .timer
        .configure(owner, Some(&timezone_input), &format_key, position.key())
        .await;
    if let Err(error) = configured {
        tracing::info!("Timer setup of {owner} rejected: {error}");
        return Ok(());
    }
    form.clear().await?;
    let markup = Some(keyboards::timer::after_setup());
    app.core
        .delivery
        .replace_message(message, texts::TIMER_CONFIGURED_TEXT, MEDIA, markup)
        .await
        .map(drop)
}

async fn on_timer_action(
    query: Ctx<CallbackQuery>,
    action: TimerAction,
    app: Data<App>,
    form: Form,
) -> HandlerResult {
    let keeps_form = matches!(action, TimerAction::Format(_) | TimerAction::Position(_));
    if !keeps_form {
        form.clear().await?;
    }
    let Some(message) = guard::admit_callback(&app, &query).await? else {
        return Ok(());
    };
    let timer = &app.features.timer;
    let owner = query.from.id.0;
    match action {
        TimerAction::Menu => show_menu(&app, &query, message).await?,
        TimerAction::Setup => {
            form.set(TimerForm::Timezone).await?;
            app.core
                .delivery
                .replace_message(message, texts::TIMER_SETUP_TIMEZONE_TEXT, MEDIA, None)
                .await?;
        }
        TimerAction::Enable => {
            if let Some(alert) = enable_alert(timer.enable(owner).await?) {
                app.core
                    .delivery
                    .answer_callback(&query.id, Some(alert), true)
                    .await?;
                return Ok(());
            }
            show_menu(&app, &query, message).await?;
        }
        TimerAction::Disable => {
            timer.disable(owner).await?;
            show_menu(&app, &query, message).await?;
        }
        TimerAction::Format(format) => choose_format(&app, message, &form, format).await?,
        TimerAction::Position(position) => {
            choose_position(&app, owner, message, &form, position).await?
        }
    }
    guard::acknowledge(&app, &query).await?;
    Ok(())
}

pub fn router() -> Router {
    Router::new()
        .message(
            state(TimerForm::Timezone) & chat_type(ChatType::Private) & is_not_command,
            on_timezone_input,
        )
        .callback_query(callback::<TimerAction>(), on_timer_action)
}
