use paperplane::filters::{any, callback, chat_type, command};
use paperplane::no_state;
use paperplane::types::{CallbackQuery, ChatMember, ChatMemberUpdated, ChatType, Message, User};
use paperplane::{Ctx, Data, Fsm, HandlerResult, Router};

use super::guard;
use super::states::AutoResponderForm;
use crate::app::App;
use crate::config;
use crate::error::Result;
use crate::telegram::screen_media::ScreenMedia;
use crate::ui::actions::StartAction;
use crate::ui::{keyboards, texts};
use crate::util::html;

const FALLBACK_NAME: &str = "друг";

pub fn start_text(first_name: &str) -> String {
    let name = if first_name.is_empty() {
        FALLBACK_NAME
    } else {
        first_name
    };
    texts::START_TEXT_TEMPLATE.replace("{first_name}", &html::quote(name))
}

async fn on_start(
    message: Ctx<Message>,
    app: Data<App>,
    fsm: Fsm<AutoResponderForm>,
) -> HandlerResult {
    fsm.clear().await?;
    if !guard::enter(&app, &message, Some("/start")).await? {
        return Ok(());
    }
    if let Some(user) = message.from.as_ref() {
        let chat = message.chat.id.0;
        match message.text.as_deref() {
            Some("/start account") => super::onliner::send_menu(&app, user.id.0, chat).await?,
            Some("/start responder") => {
                super::auto_responder::send_menu(&app, user.id.0, chat).await?
            }
            _ => send_home(&app, chat, user).await?,
        }
    }
    Ok(())
}

pub async fn send_home(app: &App, chat_id: i64, user: &User) -> Result<()> {
    let text = start_text(&user.first_name);
    if app
        .features
        .welcome
        .send(
            chat_id,
            user,
            &text,
            keyboards::start::home(config::get().miniapp_url.as_deref()),
        )
        .await?
    {
        return Ok(());
    }
    let markup = Some(keyboards::start::home(config::get().miniapp_url.as_deref()));
    app.core
        .delivery
        .send_screen(chat_id, &text, Some(ScreenMedia::Start), markup)
        .await
        .map(drop)
}

async fn on_help(message: Ctx<Message>, app: Data<App>) -> HandlerResult {
    if guard::enter(&app, &message, Some("/help")).await? {
        app.core
            .delivery
            .send_screen(message.chat.id.0, texts::HELP_TEXT, None, None)
            .await?;
    }
    Ok(())
}

async fn on_start_action(
    query: Ctx<CallbackQuery>,
    action: StartAction,
    app: Data<App>,
    fsm: Fsm<AutoResponderForm>,
) -> HandlerResult {
    if action != StartAction::Instruction {
        fsm.clear().await?;
    }
    let Some(message) = guard::admit_callback(&app, &query).await? else {
        return Ok(());
    };
    let (text, media, markup) = match action {
        StartAction::Home => (
            start_text(&query.from.first_name),
            ScreenMedia::Start,
            keyboards::start::home(config::get().miniapp_url.as_deref()),
        ),
        StartAction::Instruction => (
            texts::START_INSTRUCTION_TEXT
                .replace("{bot_username}", &html::quote(&app.core.bot_username)),
            ScreenMedia::Instruction,
            keyboards::start::instruction(),
        ),
        StartAction::Features => (
            texts::FEATURES_MENU_TEXT.to_owned(),
            ScreenMedia::Features,
            keyboards::start::features(),
        ),
    };
    app.core
        .delivery
        .replace_message(message, &text, Some(media), Some(markup))
        .await?;
    guard::acknowledge(&app, &query).await?;
    Ok(())
}

async fn on_unknown(message: Ctx<Message>, app: Data<App>) -> HandlerResult {
    if guard::enter(&app, &message, None).await? {
        app.core
            .delivery
            .send_screen(message.chat.id.0, texts::UNKNOWN_TEXT, None, None)
            .await?;
    }
    Ok(())
}

async fn on_unknown_callback(
    query: Ctx<CallbackQuery>,
    app: Data<App>,
    fsm: Fsm<AutoResponderForm>,
) -> HandlerResult {
    fsm.clear().await?;
    if guard::admit_callback(&app, &query).await?.is_some() {
        app.core
            .delivery
            .answer_callback(&query.id, Some("Меню устарело. Откройте /start."), false)
            .await?;
    }
    Ok(())
}

async fn on_membership(event: Ctx<ChatMemberUpdated>, app: Data<App>) -> HandlerResult {
    if event.chat.kind != ChatType::Private {
        return Ok(());
    }
    let is_gone =
        |member: &ChatMember| matches!(member, ChatMember::Left(_) | ChatMember::Banned(_));
    let blocked = is_gone(&event.new_chat_member);
    if blocked != is_gone(&event.old_chat_member) {
        let reachability = &app.core.reachability;
        if blocked {
            reachability.mark_blocked_user(event.from.id.0).await;
        } else {
            reachability.mark_reachable_user(event.from.id.0).await;
        }
    }
    Ok(())
}

pub fn router() -> Router {
    Router::new()
        .my_chat_member(any(), on_membership)
        .message(command("start") & chat_type(ChatType::Private), on_start)
        .message(command("help") & chat_type(ChatType::Private), on_help)
        .callback_query(callback::<StartAction>(), on_start_action)
}

pub fn fallback_router() -> Router {
    Router::new()
        .message(no_state() & chat_type(ChatType::Private), on_unknown)
        .callback_query(any(), on_unknown_callback)
}
