use paperplane::types::{CallbackQuery, ChatType, MaybeInaccessibleMessage, Message};

use crate::app::App;
use crate::error::Result;
use crate::services::access::Admission;

const SUBSCRIPTION_ALERT: &str = "Сначала подпишитесь на канал.";

pub fn callback_message(callback: &CallbackQuery) -> Option<&Message> {
    match callback.message.as_ref()? {
        MaybeInaccessibleMessage::Message(message) => Some(message),
        _ => None,
    }
}

pub fn is_private(message: &Message) -> bool {
    matches!(message.chat.kind, ChatType::Private)
}

pub async fn admit_message(app: &App, message: &Message) -> Result<bool> {
    let Some(user) = message.from.as_ref() else {
        return Ok(false);
    };
    let chat_id = message.chat.id.0;
    match app.core.access.check(user, Some(chat_id)).await? {
        Admission::Allowed => Ok(true),
        Admission::Banned | Admission::Disabled | Admission::SubscriptionRequired => Ok(false),
    }
}

pub async fn enter(app: &App, message: &Message, command: Option<&str>) -> Result<bool> {
    let Some(user) = message.from.as_ref() else {
        return Ok(false);
    };
    app.core
        .profiles
        .register_private(user, message.chat.id.0)
        .await?;
    if let Some(command) = command {
        app.core.profiles.record_command(user.id.0, command).await?;
    }
    admit_message(app, message).await
}

pub async fn admit_callback<'a>(
    app: &App,
    callback: &'a CallbackQuery,
) -> Result<Option<&'a Message>> {
    let delivery = &app.core.delivery;
    let Some(message) = callback_message(callback).filter(|message| is_private(message)) else {
        delivery.answer_callback(&callback.id, None, false).await?;
        return Ok(None);
    };
    let alert = match app
        .core
        .access
        .check(&callback.from, Some(message.chat.id.0))
        .await?
    {
        Admission::Allowed => return Ok(Some(message)),
        Admission::Banned | Admission::Disabled => None,
        Admission::SubscriptionRequired => Some(SUBSCRIPTION_ALERT),
    };
    delivery
        .answer_callback(&callback.id, alert, alert.is_some())
        .await?;
    Ok(None)
}

pub async fn acknowledge(app: &App, callback: &CallbackQuery) -> Result<()> {
    app.core
        .delivery
        .answer_callback(&callback.id, None, false)
        .await
}
