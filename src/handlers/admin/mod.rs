mod bans;
mod broadcast;
mod screen;

use std::time::Duration;

use paperplane::filters::{callback, chat_type, command};
use paperplane::types::{CallbackQuery, ChatType, Message};
use paperplane::{Ctx, Data, HandlerResult, Router, state_in};

use self::screen::{Form, Screen};
use super::filters::is_not_command;
use super::guard;
use super::start;
use super::states::{self, AdminForm};
use crate::app::App;
use crate::error::Result;
use crate::services::access::is_admin;
use crate::telegram::screen_media::ScreenMedia;
use crate::ui::actions::AdminAction;
use crate::ui::admin_texts as texts;
use crate::ui::keyboards;

const SHUTDOWN_TASK: &str = "admin-shutdown";
const SHUTDOWN_DELAY: Duration = Duration::from_secs(15);

fn is_admin_message(message: &Message) -> bool {
    message.chat.kind == ChatType::Private
        && message
            .from
            .as_ref()
            .is_some_and(|user| is_admin(user.id.0))
}

async fn panel_markup() -> Result<paperplane::types::InlineKeyboardMarkup> {
    Ok(keyboards::admin::panel())
}

async fn show_panel(screen: &Screen<'_>, replace: bool) -> Result<()> {
    let panel = &screen.app.features.admin_panel;
    let view = panel.build().await?;
    let markup = Some(panel_markup().await?);
    if replace {
        screen.replace(&view.text, markup).await?;
    } else {
        screen.send(&view.text, markup).await?;
    }
    panel.send_users_file(screen.chat_id(), view).await;
    Ok(())
}

fn admin_link(message: &Message) -> bool {
    is_admin_message(message) && message.text.as_deref() == Some("/start broadcast")
}

async fn on_admin_link(message: Ctx<Message>, app: Data<App>, form: Form) -> HandlerResult {
    form.clear().await?;
    let screen = Screen {
        app: &app,
        message: &message,
        form: &form,
    };
    screen
        .ask(
            AdminForm::BroadcastText,
            texts::BROADCAST_STEP1,
            Some(keyboards::admin::broadcast_step()),
        )
        .await?;
    Ok(())
}

async fn on_admin_command(message: Ctx<Message>, app: Data<App>, form: Form) -> HandlerResult {
    if !is_admin_message(&message) {
        return Ok(());
    }
    form.clear().await?;
    if let Some(user) = message.from.as_ref() {
        app.core
            .profiles
            .record_command(user.id.0, "/admin")
            .await?;
    }
    show_panel(
        &Screen {
            app: &app,
            message: &message,
            form: &form,
        },
        false,
    )
    .await?;
    Ok(())
}

async fn receive_search(screen: &Screen<'_>, message: &Message) -> Result<()> {
    let result = screen
        .app
        .features
        .admin_panel
        .search_text(message.text.as_deref().unwrap_or_default())
        .await?;
    screen.form.clear().await?;
    screen.send_with_back(&result).await
}

async fn route_input(screen: &Screen<'_>, state: AdminForm, message: &Message) -> Result<()> {
    match state {
        AdminForm::SearchQuery => receive_search(screen, message).await,
        AdminForm::BanTarget => bans::receive_target(screen, message).await,
        AdminForm::BanReason => bans::receive_reason(screen, message).await,
        AdminForm::BanDuration => bans::receive_typed_duration(screen, message).await,
        AdminForm::UnbanTarget => bans::receive_unban_target(screen, message).await,
        AdminForm::BroadcastText => broadcast::receive_text(screen, message).await,
        AdminForm::BroadcastMedia => broadcast::receive_media(screen, message).await,
        AdminForm::BroadcastButtonText => broadcast::receive_button_text(screen, message).await,
        AdminForm::BroadcastButtonUrl => broadcast::receive_button_url(screen, message).await,
        AdminForm::BroadcastButtonChoice
        | AdminForm::BroadcastButtonStyle
        | AdminForm::BroadcastConfirmation => Ok(()),
    }
}

async fn on_admin_input(message: Ctx<Message>, app: Data<App>, form: Form) -> HandlerResult {
    let Some(state) = states::current(&form)
        .await?
        .filter(|_| is_admin_message(&message))
    else {
        return Ok(());
    };
    route_input(
        &Screen {
            app: &app,
            message: &message,
            form: &form,
        },
        state,
        &message,
    )
    .await?;
    Ok(())
}

fn schedule_shutdown(app: &App, pending: Message) {
    let app = app.clone();
    let tasks = std::sync::Arc::clone(&app.core.tasks);
    tasks.replace(SHUTDOWN_TASK, async move {
        tokio::time::sleep(SHUTDOWN_DELAY).await;
        app.core.flags.set_bot_enabled(false).await?;
        let markup = Some(keyboards::admin::shutdown_enable());
        app.core
            .delivery
            .replace_message(
                &pending,
                texts::SHUTDOWN_DONE,
                Some(ScreenMedia::Admin),
                markup,
            )
            .await
            .map(drop)
    });
}

const fn required_state(action: AdminAction) -> Option<AdminForm> {
    match action {
        AdminAction::BroadcastSkipMedia => Some(AdminForm::BroadcastMedia),
        AdminAction::BroadcastAddButton | AdminAction::BroadcastSkipButton => {
            Some(AdminForm::BroadcastButtonChoice)
        }
        AdminAction::BroadcastConfirm => Some(AdminForm::BroadcastConfirmation),
        AdminAction::BanDuration(_) => Some(AdminForm::BanDuration),
        AdminAction::BroadcastStyle(_) => Some(AdminForm::BroadcastButtonStyle),
        _ => None,
    }
}

async fn run_action(screen: &Screen<'_>, query: &CallbackQuery, action: AdminAction) -> Result<()> {
    let app = screen.app;
    let back = keyboards::admin::back_to_panel;
    match action {
        AdminAction::Panel | AdminAction::BroadcastCancel => {
            screen.form.clear().await?;
            show_panel(screen, true).await?;
        }
        AdminAction::Back => {
            screen.form.clear().await?;
            app.core
                .delivery
                .delete_quietly(screen.chat_id(), screen.message.message_id)
                .await;
            start::send_home(app, screen.chat_id(), &query.from).await?;
        }
        AdminAction::Search => {
            screen
                .prompt(AdminForm::SearchQuery, texts::SEARCH_PROMPT, back())
                .await?
        }
        AdminAction::Ban => {
            screen
                .prompt(AdminForm::BanTarget, texts::BAN_TARGET_PROMPT, back())
                .await?
        }
        AdminAction::Unban => {
            screen
                .prompt(AdminForm::UnbanTarget, texts::UNBAN_TARGET_PROMPT, back())
                .await?
        }
        AdminAction::Shutdown => {
            let pending = screen
                .replace(
                    texts::SHUTDOWN_PENDING,
                    Some(keyboards::admin::shutdown_cancel()),
                )
                .await?;
            schedule_shutdown(app, pending);
        }
        AdminAction::ShutdownCancel => {
            app.core.tasks.cancel(SHUTDOWN_TASK);
            app.core.flags.set_bot_enabled(true).await?;
            screen
                .replace(texts::SHUTDOWN_CANCELLED, Some(back()))
                .await?;
        }
        AdminAction::ShutdownEnable => {
            app.core.flags.set_bot_enabled(true).await?;
            show_panel(screen, true).await?;
        }
        AdminAction::Broadcast => broadcast::start(screen).await?,
        AdminAction::BroadcastSkipMedia => broadcast::skip_media(screen).await?,
        AdminAction::BroadcastAddButton => broadcast::add_button(screen).await?,
        AdminAction::BroadcastSkipButton => broadcast::skip_button(screen).await?,
        AdminAction::BroadcastStyle(style) => broadcast::choose_style(screen, style).await?,
        AdminAction::BroadcastConfirm => broadcast::confirm(screen).await?,
        AdminAction::BanDuration(term) => bans::receive_chosen_term(screen, term).await?,
        AdminAction::Expired => {}
    }
    Ok(())
}

async fn on_admin_action(
    query: Ctx<CallbackQuery>,
    action: AdminAction,
    app: Data<App>,
    form: Form,
) -> HandlerResult {
    let delivery = &app.core.delivery;
    let Some(message) = guard::callback_message(&query)
        .filter(|message| guard::is_private(message) && is_admin(query.from.id.0))
    else {
        delivery.answer_callback(&query.id, None, false).await?;
        return Ok(());
    };
    let current = states::current(&form).await?;
    let expired = action == AdminAction::Expired
        || required_state(action).is_some_and(|required| current != Some(required));
    if expired {
        delivery
            .answer_callback(&query.id, Some(texts::EXPIRED_STEP_ALERT), true)
            .await?;
        return Ok(());
    }
    run_action(
        &Screen {
            app: &app,
            message,
            form: &form,
        },
        &query,
        action,
    )
    .await?;
    guard::acknowledge(&app, &query).await?;
    Ok(())
}

pub fn router() -> Router {
    Router::new()
        .message(
            command("start") & chat_type(ChatType::Private) & admin_link,
            on_admin_link,
        )
        .message(
            command("admin") & chat_type(ChatType::Private),
            on_admin_command,
        )
        .message(
            state_in::<AdminForm>() & chat_type(ChatType::Private) & is_not_command,
            on_admin_input,
        )
        .callback_query(callback::<AdminAction>(), on_admin_action)
}
