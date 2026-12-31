use paperplane::filters::{callback, chat_type};
use paperplane::types::{CallbackQuery, ChatType, InlineKeyboardMarkup, Message};
use paperplane::{Ctx, Data, Fsm, HandlerResult, Router, state};
use serde::{Deserialize, Serialize};

use super::filters::{is_not_bot_command, is_not_command};
use super::states::CardsForm;
use super::{guard, onliner};
use crate::app::App;
use crate::error::Result;
use crate::models::cards::CardTarget;
use crate::services::cards::{CardSetupError, DetectedCommand, normalize_command, parse_interval};
use crate::ui::actions::CardsAction;
use crate::ui::cards_view::{self, IMMEDIATE_ATTEMPT};
use crate::ui::format::TimeStyle;
use crate::ui::{keyboards, texts};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct CardDraft {
    chat_ref: Option<String>,
    command: Option<String>,
    probe: Option<DetectedCommand>,
}

type Form = Fsm<CardsForm, CardDraft>;

const fn setup_error_text(error: CardSetupError) -> &'static str {
    match error {
        CardSetupError::AccountRequired => texts::ACCOUNT_REQUIRED_TEXT,
        CardSetupError::BlockedTarget => texts::CARDS_BLOCKED_TARGET_TEXT,
        CardSetupError::InvalidChat | CardSetupError::NotFound => texts::CARDS_INVALID_CHAT_TEXT,
        CardSetupError::TargetLimit => texts::CARDS_LIMIT_TEXT,
        CardSetupError::Duplicate => texts::CARDS_DUPLICATE_TEXT,
    }
}

async fn menu(app: &App, owner: i64) -> Result<(String, InlineKeyboardMarkup)> {
    let targets = app.features.cards.targets(owner).await?;
    let authorized = app.features.account.has_session(owner).await?;
    Ok((
        cards_view::menu_text(&targets, authorized),
        keyboards::cards::menu(&targets, authorized),
    ))
}

pub async fn send_menu(app: &App, owner: i64, chat_id: i64) -> Result<()> {
    let (text, markup) = menu(app, owner).await?;
    app.core
        .delivery
        .send_screen(chat_id, &text, None, Some(markup))
        .await
        .map(drop)
}

async fn show_menu(app: &App, owner: i64, message: &Message) -> Result<()> {
    let (text, markup) = menu(app, owner).await?;
    app.core
        .delivery
        .replace_message(message, &text, None, Some(markup))
        .await
        .map(drop)
}

async fn item_text(app: &App, target: &CardTarget) -> String {
    let next_attempt = match target.next_attempt_at.filter(|_| target.enabled) {
        Some(moment) => {
            app.core
                .zones
                .time_html(
                    Some(moment),
                    Some(target.owner_user_id),
                    TimeStyle::Relative,
                )
                .await
        }
        None => IMMEDIATE_ATTEMPT.to_owned(),
    };
    cards_view::item_text(target, &next_attempt)
}

async fn show_target(
    app: &App,
    query: &CallbackQuery,
    message: &Message,
    target: Option<CardTarget>,
    notice: Option<&str>,
) -> Result<()> {
    let Some(target) = target else {
        show_menu(app, query.from.id.0, message).await?;
        return guard::acknowledge(app, query).await;
    };
    let text = item_text(app, &target).await;
    app.core
        .delivery
        .replace_message(message, &text, None, Some(keyboards::cards::item(&target)))
        .await?;
    app.core
        .delivery
        .answer_callback(&query.id, notice, false)
        .await
}

async fn toggle(
    app: &App,
    query: &CallbackQuery,
    message: &Message,
    target_id: u64,
    enabled: bool,
) -> Result<()> {
    let owner = query.from.id.0;
    let target = match app.features.cards.toggle(owner, target_id, enabled).await? {
        Ok(target) => Some(target),
        Err(CardSetupError::AccountRequired) => {
            return onliner::prompt_cards_account(app, query, message).await;
        }
        Err(_) => None,
    };
    show_target(
        app,
        query,
        message,
        target,
        Some(if enabled {
            "Включено"
        } else {
            "Выключено"
        }),
    )
    .await
}

async fn delete(app: &App, query: &CallbackQuery, message: &Message, target_id: u64) -> Result<()> {
    let owner = query.from.id.0;
    app.features.cards.delete(owner, target_id).await?;
    let targets = app.features.cards.targets(owner).await?;
    let authorized = app.features.account.has_session(owner).await?;
    let markup = Some(keyboards::cards::menu(&targets, authorized));
    app.core
        .delivery
        .replace_message(message, texts::CARDS_DELETED_TEXT, None, markup)
        .await?;
    guard::acknowledge(app, query).await
}

async fn start_setup(
    app: &App,
    query: &CallbackQuery,
    message: &Message,
    form: &Form,
) -> Result<()> {
    if !app.features.account.has_session(query.from.id.0).await? {
        return onliner::prompt_cards_account(app, query, message).await;
    }
    form.set(CardsForm::Chat).await?;
    let markup = Some(keyboards::cards::setup_cancel());
    app.core
        .delivery
        .replace_message(message, texts::CARDS_SETUP_CHAT_TEXT, None, markup)
        .await?;
    guard::acknowledge(app, query).await
}

async fn on_cards_action(
    query: Ctx<CallbackQuery>,
    action: CardsAction,
    app: Data<App>,
    form: Form,
) -> HandlerResult {
    form.clear().await?;
    let Some(message) = guard::admit_callback(&app, &query).await? else {
        return Ok(());
    };
    let owner = query.from.id.0;
    match action {
        CardsAction::Menu => {
            show_menu(&app, owner, message).await?;
            guard::acknowledge(&app, &query).await?;
        }
        CardsAction::Add => start_setup(&app, &query, message, &form).await?,
        CardsAction::Item(target_id) => {
            let target = app.features.cards.get(owner, target_id).await?;
            show_target(&app, &query, message, target, None).await?;
        }
        CardsAction::Enable(target_id) => toggle(&app, &query, message, target_id, true).await?,
        CardsAction::Disable(target_id) => toggle(&app, &query, message, target_id, false).await?,
        CardsAction::Delete(target_id) => delete(&app, &query, message, target_id).await?,
    }
    Ok(())
}

async fn input_owner(app: &App, message: &Message) -> Result<Option<i64>> {
    if !guard::admit_message(app, message).await? {
        return Ok(None);
    }
    Ok(message.from.as_ref().map(|user| user.id.0))
}

async fn send_setup_step(app: &App, chat_id: i64, text: &str) -> Result<()> {
    let markup = Some(keyboards::cards::setup_cancel());
    app.core
        .delivery
        .send_screen(chat_id, text, None, markup)
        .await
        .map(drop)
}

async fn on_chat_input(message: Ctx<Message>, app: Data<App>, form: Form) -> HandlerResult {
    let Some(owner) = input_owner(&app, &message).await? else {
        return Ok(());
    };
    let chat_id = message.chat.id.0;
    let cards = &app.features.cards;
    let chat_ref = match cards
        .prepare_chat(owner, message.text.as_deref().unwrap_or_default())
        .await?
    {
        Ok(chat_ref) => chat_ref,
        Err(CardSetupError::AccountRequired) => {
            form.clear().await?;
            let markup = Some(keyboards::onliner::cards_account_required());
            app.core
                .delivery
                .send_screen(chat_id, texts::ACCOUNT_REQUIRED_TEXT, None, markup)
                .await?;
            return Ok(());
        }
        Err(error) => {
            send_setup_step(&app, chat_id, setup_error_text(error)).await?;
            return Ok(());
        }
    };
    app.core
        .delivery
        .send_screen(chat_id, texts::CARDS_DETECTING_TEXT, None, None)
        .await?;
    let detected = cards.detect_command(owner, &chat_ref).await;
    let (next_state, text) = match &detected {
        Some(probe) => (
            CardsForm::Interval,
            cards_view::detected_text(&probe.command),
        ),
        None => (
            CardsForm::Command,
            texts::CARDS_SETUP_COMMAND_TEXT.to_owned(),
        ),
    };
    form.update(move |draft| {
        draft.chat_ref = Some(chat_ref);
        draft.command = detected.as_ref().map(|probe| probe.command.clone());
        draft.probe = detected;
    })
    .await?;
    form.set(next_state).await?;
    send_setup_step(&app, chat_id, &text).await?;
    Ok(())
}

async fn on_command_input(message: Ctx<Message>, app: Data<App>, form: Form) -> HandlerResult {
    if input_owner(&app, &message).await?.is_none() {
        return Ok(());
    }
    let chat_id = message.chat.id.0;
    let Some(command) = message.text.as_deref().and_then(normalize_command) else {
        send_setup_step(&app, chat_id, texts::CARDS_INVALID_COMMAND_TEXT).await?;
        return Ok(());
    };
    form.update(move |draft| {
        draft.command = Some(command);
        draft.probe = None;
    })
    .await?;
    form.set(CardsForm::Interval).await?;
    send_setup_step(&app, chat_id, texts::CARDS_SETUP_INTERVAL_TEXT).await?;
    Ok(())
}

async fn on_interval_input(message: Ctx<Message>, app: Data<App>, form: Form) -> HandlerResult {
    let Some(owner) = input_owner(&app, &message).await? else {
        return Ok(());
    };
    let chat_id = message.chat.id.0;
    let draft = form.data().await?;
    let (Some(chat_ref), Some(command)) = (draft.chat_ref, draft.command) else {
        form.clear().await?;
        send_menu(&app, owner, chat_id).await?;
        return Ok(());
    };
    let Some(interval) = message.text.as_deref().and_then(parse_interval) else {
        send_setup_step(&app, chat_id, texts::CARDS_INVALID_INTERVAL_TEXT).await?;
        return Ok(());
    };
    form.clear().await?;
    let delivery = &app.core.delivery;
    match app
        .features
        .cards
        .create_target(owner, &chat_ref, &command, interval, draft.probe)
        .await?
    {
        Ok(target) => {
            let text = format!(
                "{}\n\n{}",
                texts::CARDS_SAVED_TEXT,
                item_text(&app, &target).await
            );
            delivery.send_screen(chat_id, &text, None, None).await?;
        }
        Err(error) => {
            delivery
                .send_screen(chat_id, setup_error_text(error), None, None)
                .await?;
        }
    }
    send_menu(&app, owner, chat_id).await?;
    Ok(())
}

pub fn router() -> Router {
    Router::new()
        .message(
            state(CardsForm::Chat) & chat_type(ChatType::Private) & is_not_command,
            on_chat_input,
        )
        .message(
            state(CardsForm::Command) & chat_type(ChatType::Private) & is_not_bot_command,
            on_command_input,
        )
        .message(
            state(CardsForm::Interval) & chat_type(ChatType::Private) & is_not_command,
            on_interval_input,
        )
        .callback_query(callback::<CardsAction>(), on_cards_action)
}
