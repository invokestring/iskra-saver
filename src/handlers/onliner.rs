use paperplane::filters::{callback, chat_type};
use paperplane::types::{CallbackQuery, ChatType, InlineKeyboardMarkup, Message};
use paperplane::{Ctx, Data, Fsm, HandlerResult, Router, state};
use serde::{Deserialize, Serialize};

use super::filters::is_not_command;
use super::states::{self, OnlinerForm};
use super::{cards, guard};
use crate::app::App;
use crate::error::{Error, Result};
use crate::models::account::AccountRecord;
use crate::mtproto::AccountError;
use crate::services::account::LoginStep;
use crate::telegram::delivery::{Outgoing, Target};
use crate::ui::actions::OnlinerAction;
use crate::ui::{keyboards, texts};
use crate::util::html;

const CODE_LENGTH: usize = 5;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
enum ReturnTo {
    #[default]
    Onliner,
    Cards,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct LoginDraft {
    return_to: ReturnTo,
    prompt_message_id: Option<i64>,
    code: String,
}

type Form = Fsm<OnlinerForm, LoginDraft>;

fn menu_text(record: Option<&AccountRecord>) -> String {
    let Some(AccountRecord {
        account_label: Some(label),
        onliner_enabled,
        ..
    }) = record
    else {
        return texts::ONLINER_MENU_TEXT.to_owned();
    };
    format!(
        "{}\n\n<blockquote>Аккаунт: <b>{}</b>\nСтатус: <b>{}</b></blockquote>",
        texts::ONLINER_MENU_TEXT,
        html::quote(label),
        texts::status(*onliner_enabled)
    )
}

fn code_text(code: &str) -> String {
    let entered = code.chars().count();
    format!(
        "{}\n\n<blockquote>Код: <b>{}{}</b>\nВведено: <b>{entered}/{CODE_LENGTH}</b></blockquote>",
        texts::ONLINER_SETUP_CODE_TEXT,
        "•".repeat(entered),
        "·".repeat(CODE_LENGTH.saturating_sub(entered)),
    )
}

fn failure_text(error: &Error) -> &'static str {
    match error {
        Error::Account(AccountError::NotConfigured) => texts::ONLINER_CONFIG_ERROR_TEXT,
        _ => texts::ONLINER_AUTH_FAILED_TEXT,
    }
}

enum CodeEdit {
    Changed(String),
    Unchanged,
    Submit,
}

fn apply_code_action(action: OnlinerAction, code: &str) -> CodeEdit {
    let updated = match action {
        OnlinerAction::CodeDigit(digit) if code.chars().count() < CODE_LENGTH => {
            format!("{code}{digit}")
        }
        OnlinerAction::CodeBackspace => code
            .chars()
            .take(code.chars().count().saturating_sub(1))
            .collect(),
        OnlinerAction::CodeClear => String::new(),
        OnlinerAction::CodeSubmit => return CodeEdit::Submit,
        _ => return CodeEdit::Unchanged,
    };
    if updated == code {
        CodeEdit::Unchanged
    } else {
        CodeEdit::Changed(updated)
    }
}

async fn menu(app: &App, owner: i64) -> Result<(String, InlineKeyboardMarkup)> {
    let record = app.features.account.record(owner).await?;
    let enabled = record.as_ref().is_some_and(|record| record.onliner_enabled);
    let configured = record.as_ref().is_some_and(AccountRecord::is_authorized);
    Ok((
        menu_text(record.as_ref()),
        keyboards::onliner::menu(enabled, configured),
    ))
}

async fn show_menu(app: &App, owner: i64, message: &Message) -> Result<()> {
    let (text, markup) = menu(app, owner).await?;
    app.core
        .delivery
        .replace_message(message, &text, None, Some(markup))
        .await
        .map(drop)
}

pub(super) async fn send_menu(app: &App, owner: i64, chat_id: i64) -> Result<()> {
    let (text, markup) = menu(app, owner).await?;
    app.core
        .delivery
        .send_screen(chat_id, &text, None, Some(markup))
        .await
        .map(drop)
}

async fn delete_prompt(app: &App, form: &Form, chat_id: i64) -> Result<()> {
    if let Some(prompt_id) = form.data().await?.prompt_message_id {
        app.core.delivery.delete_quietly(chat_id, prompt_id).await;
        form.update(|draft| draft.prompt_message_id = None).await?;
    }
    Ok(())
}

async fn remember_prompt(form: &Form, sent: &Message) -> Result<()> {
    let prompt_id = sent.message_id;
    form.update(move |draft| draft.prompt_message_id = Some(prompt_id))
        .await
        .map_err(Error::from)
}

async fn ask_phone(app: &App, form: &Form, message: &Message, return_to: ReturnTo) -> Result<()> {
    form.clear().await?;
    form.set(OnlinerForm::Phone).await?;
    form.update(move |draft| draft.return_to = return_to)
        .await?;
    let markup = Some(keyboards::onliner::setup_cancel());
    let sent = app
        .core
        .delivery
        .replace_message(message, texts::ONLINER_SETUP_PHONE_TEXT, None, markup)
        .await?;
    remember_prompt(form, &sent).await
}

async fn accept_input(app: &App, message: &Message) -> Result<Option<(i64, String)>> {
    if !guard::admit_message(app, message).await? {
        return Ok(None);
    }
    let (Some(user), Some(text)) = (message.from.as_ref(), message.text.clone()) else {
        return Ok(None);
    };
    app.core
        .delivery
        .delete_quietly(message.chat.id.0, message.message_id)
        .await;
    Ok(Some((user.id.0, text)))
}

async fn on_phone_input(message: Ctx<Message>, app: Data<App>, form: Form) -> HandlerResult {
    let Some((owner, phone)) = accept_input(&app, &message).await? else {
        return Ok(());
    };
    let chat_id = message.chat.id.0;
    delete_prompt(&app, &form, chat_id).await?;
    if let Err(error) = app.features.account.begin_login(owner, &phone).await {
        tracing::warn!("Account phone authorization failed: {error}");
        form.clear().await?;
        app.core
            .delivery
            .send_screen(chat_id, failure_text(&error), None, None)
            .await?;
        return Ok(());
    }
    form.set(OnlinerForm::Code).await?;
    form.update(|draft| draft.code.clear()).await?;
    let markup = Some(keyboards::onliner::code(0, CODE_LENGTH));
    let sent = app
        .core
        .delivery
        .send_screen(chat_id, &code_text(""), None, markup)
        .await?;
    remember_prompt(&form, &sent).await?;
    Ok(())
}

async fn on_code_input(message: Ctx<Message>, app: Data<App>, form: Form) -> HandlerResult {
    if accept_input(&app, &message).await?.is_none() {
        return Ok(());
    }
    let chat_id = message.chat.id.0;
    let code = form.data().await?.code;
    delete_prompt(&app, &form, chat_id).await?;
    let markup = Some(keyboards::onliner::code(code.chars().count(), CODE_LENGTH));
    let sent = app
        .core
        .delivery
        .send_screen(chat_id, &code_text(&code), None, markup)
        .await?;
    remember_prompt(&form, &sent).await?;
    Ok(())
}

async fn on_password_input(message: Ctx<Message>, app: Data<App>, form: Form) -> HandlerResult {
    let Some((owner, password)) = accept_input(&app, &message).await? else {
        return Ok(());
    };
    let chat_id = message.chat.id.0;
    if let Err(error) = app
        .features
        .account
        .complete_password(owner, &password)
        .await
    {
        tracing::warn!("Account password authorization failed: {error}");
        app.features.account.cancel_login(owner).await;
        delete_prompt(&app, &form, chat_id).await?;
        form.clear().await?;
        app.core
            .delivery
            .send_screen(chat_id, failure_text(&error), None, None)
            .await?;
        return Ok(());
    }
    delete_prompt(&app, &form, chat_id).await?;
    finish(&app, &form, owner, chat_id).await?;
    Ok(())
}

async fn after_login_text(app: &App, owner: i64, return_to: ReturnTo) -> Result<String> {
    let account = &app.features.account;
    if return_to == ReturnTo::Onliner {
        return Ok(match account.set_onliner_enabled(owner, true).await {
            Ok(()) => texts::ONLINER_SAVED_TEXT.to_owned(),
            Err(error) => {
                tracing::warn!("Account authorized, but the session did not start: {error}");
                texts::ONLINER_AUTH_FAILED_TEXT.to_owned()
            }
        });
    }
    if account.session_needed(owner).await? {
        account.acquire(owner).await;
    }
    let label = account
        .record(owner)
        .await?
        .and_then(|record| record.account_label);
    let Some(label) = label.filter(|label| !label.is_empty()) else {
        return Ok("Аккаунт подключён. Онлайнер можно включить отдельно.".to_owned());
    };
    Ok(texts::ACCOUNT_AUTHORIZED_TEXT.replace("{label}", &html::quote(&label)))
}

async fn finish(app: &App, form: &Form, owner: i64, chat_id: i64) -> Result<()> {
    let return_to = form.data().await?.return_to;
    form.clear().await?;
    let text = after_login_text(app, owner, return_to).await?;
    app.core
        .delivery
        .send_screen(chat_id, &text, None, None)
        .await?;
    match return_to {
        ReturnTo::Onliner => Ok(()),
        ReturnTo::Cards => cards::send_menu(app, owner, chat_id).await,
    }
}

async fn on_code_button(
    app: &App,
    query: &CallbackQuery,
    message: &Message,
    form: &Form,
    action: OnlinerAction,
) -> Result<()> {
    let delivery = &app.core.delivery;
    let code = form.data().await?.code;
    match apply_code_action(action, &code) {
        CodeEdit::Unchanged => return guard::acknowledge(app, query).await,
        CodeEdit::Changed(updated) => {
            let markup = keyboards::onliner::code(updated.chars().count(), CODE_LENGTH);
            let text = code_text(&updated);
            form.update(move |draft| draft.code = updated).await?;
            delivery
                .edit_html(
                    &Target::chat(message.chat.id.0),
                    message.message_id,
                    &text,
                    Outgoing::with_markup(markup),
                )
                .await;
            return guard::acknowledge(app, query).await;
        }
        CodeEdit::Submit if code.chars().count() < CODE_LENGTH => {
            return delivery
                .answer_callback(&query.id, Some("Введите весь код"), true)
                .await;
        }
        CodeEdit::Submit => {}
    }
    let owner = query.from.id.0;
    let account = &app.features.account;
    match account.complete_code(owner, &code).await {
        Err(error) => {
            tracing::warn!("Account code authorization failed: {error}");
            account.cancel_login(owner).await;
            form.clear().await?;
            delivery
                .replace_message(message, failure_text(&error), None, None)
                .await?;
        }
        Ok(LoginStep::PasswordRequired) => {
            form.set(OnlinerForm::Password).await?;
            let markup = Some(keyboards::onliner::setup_cancel());
            let sent = delivery
                .replace_message(message, texts::ONLINER_SETUP_PASSWORD_TEXT, None, markup)
                .await?;
            remember_prompt(form, &sent).await?;
        }
        Ok(LoginStep::Authorized) => {
            form.update(|draft| draft.prompt_message_id = None).await?;
            delivery
                .delete_quietly(message.chat.id.0, message.message_id)
                .await;
            finish(app, form, owner, message.chat.id.0).await?;
        }
    }
    guard::acknowledge(app, query).await
}

async fn on_cancel(app: &App, query: &CallbackQuery, message: &Message, form: &Form) -> Result<()> {
    let owner = query.from.id.0;
    let chat_id = message.chat.id.0;
    app.features.account.cancel_login(owner).await;
    form.update(|draft| draft.prompt_message_id = None).await?;
    form.clear().await?;
    app.core
        .delivery
        .replace_message(message, texts::ONLINER_CANCELLED_TEXT, None, None)
        .await?;
    send_menu(app, owner, chat_id).await?;
    app.core
        .delivery
        .answer_callback(&query.id, Some("Настройка отменена"), false)
        .await
}

async fn authorize_for_cards(
    app: &App,
    query: &CallbackQuery,
    message: &Message,
    form: &Form,
) -> Result<()> {
    let owner = query.from.id.0;
    let account = &app.features.account;
    if account.has_session(owner).await? {
        account.with_borrowed(owner, |_| async {}).await;
    }
    if !account.has_session(owner).await? {
        ask_phone(app, form, message, ReturnTo::Cards).await?;
        return guard::acknowledge(app, query).await;
    }
    app.core
        .delivery
        .answer_callback(&query.id, Some("Аккаунт уже авторизован"), false)
        .await?;
    app.core
        .delivery
        .send_screen(message.chat.id.0, texts::ACCOUNT_SHARED_TEXT, None, None)
        .await
        .map(drop)
}

async fn on_enable(app: &App, query: &CallbackQuery, message: &Message) -> Result<()> {
    let owner = query.from.id.0;
    let delivery = &app.core.delivery;
    if !app.features.account.has_session(owner).await? {
        return delivery
            .answer_callback(&query.id, Some("Сначала авторизуйте аккаунт."), true)
            .await;
    }
    if let Err(error) = app.features.account.set_onliner_enabled(owner, true).await {
        let alert = match error {
            Error::Account(AccountError::NotConfigured) => texts::ONLINER_CONFIG_ERROR_TEXT,
            _ => "Не удалось включить онлайнер.",
        };
        return delivery.answer_callback(&query.id, Some(alert), true).await;
    }
    show_menu(app, owner, message).await?;
    delivery
        .answer_callback(&query.id, Some("Онлайнер включён"), false)
        .await
}

async fn on_disable(app: &App, query: &CallbackQuery, message: &Message) -> Result<()> {
    let owner = query.from.id.0;
    app.features
        .account
        .set_onliner_enabled(owner, false)
        .await?;
    show_menu(app, owner, message).await?;
    app.core
        .delivery
        .answer_callback(&query.id, Some("Онлайнер выключен"), false)
        .await
}

async fn on_onliner_action(
    query: Ctx<CallbackQuery>,
    action: OnlinerAction,
    app: Data<App>,
    form: Form,
) -> HandlerResult {
    let current = states::current(&form).await?;
    if action == OnlinerAction::Cancel && current.is_some() {
        if let Some(message) =
            guard::callback_message(&query).filter(|message| guard::is_private(message))
        {
            on_cancel(&app, &query, message, &form).await?;
        } else {
            guard::acknowledge(&app, &query).await?;
        }
        return Ok(());
    }
    let Some(message) = guard::admit_callback(&app, &query).await? else {
        return Ok(());
    };
    if action.is_code_input() {
        if current == Some(OnlinerForm::Code) {
            on_code_button(&app, &query, message, &form, action).await?;
        } else {
            guard::acknowledge(&app, &query).await?;
        }
        return Ok(());
    }
    let owner = query.from.id.0;
    match action {
        OnlinerAction::Menu => {
            form.clear().await?;
            show_menu(&app, owner, message).await?;
            guard::acknowledge(&app, &query).await?;
        }
        OnlinerAction::Setup => {
            ask_phone(&app, &form, message, ReturnTo::Onliner).await?;
            guard::acknowledge(&app, &query).await?;
        }
        OnlinerAction::Enable => on_enable(&app, &query, message).await?,
        OnlinerAction::Disable => on_disable(&app, &query, message).await?,
        OnlinerAction::AuthorizeForCards => {
            authorize_for_cards(&app, &query, message, &form).await?
        }
        _ => guard::acknowledge(&app, &query).await?,
    }
    Ok(())
}

pub fn router() -> Router {
    Router::new()
        .message(
            state(OnlinerForm::Phone) & chat_type(ChatType::Private) & is_not_command,
            on_phone_input,
        )
        .message(
            state(OnlinerForm::Code) & chat_type(ChatType::Private) & is_not_command,
            on_code_input,
        )
        .message(
            state(OnlinerForm::Password) & chat_type(ChatType::Private) & is_not_command,
            on_password_input,
        )
        .callback_query(callback::<OnlinerAction>(), on_onliner_action)
}

pub async fn prompt_cards_account(
    app: &App,
    query: &CallbackQuery,
    message: &Message,
) -> Result<()> {
    let delivery = &app.core.delivery;
    delivery
        .answer_callback(&query.id, Some("Сначала авторизуйте аккаунт."), true)
        .await?;
    let markup = Some(keyboards::onliner::cards_account_required());
    delivery
        .send_screen(
            message.chat.id.0,
            texts::ACCOUNT_REQUIRED_TEXT,
            None,
            markup,
        )
        .await
        .map(drop)
}
