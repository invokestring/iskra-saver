use paperplane::types::{Chat, Message, MessageOrigin};

use crate::state::snapshot::ForwardOrigin;
use crate::ui::format;

const CHANNEL_FALLBACK: &str = "Канал";

pub fn origin_chat(message: &Message) -> Option<&Chat> {
    match message.forward_origin.as_ref()? {
        MessageOrigin::Chat(origin) => Some(&origin.sender_chat),
        MessageOrigin::Channel(origin) => Some(&origin.chat),
        _ => None,
    }
}

pub fn extract(message: &Message) -> Option<ForwardOrigin> {
    match message.forward_origin.as_ref()? {
        MessageOrigin::User(origin) => Some(ForwardOrigin {
            from_chat: false,
            name: format::user_full_name(&origin.sender_user),
            username: origin.sender_user.username.clone(),
            chat_id: Some(origin.sender_user.id.0),
        }),
        MessageOrigin::HiddenUser(origin) => {
            (!origin.sender_user_name.is_empty()).then(|| ForwardOrigin {
                from_chat: false,
                name: origin.sender_user_name.clone(),
                username: None,
                chat_id: None,
            })
        }
        _ => origin_chat(message).map(|chat| ForwardOrigin {
            from_chat: true,
            name: format::chat_title(chat).unwrap_or_else(|| CHANNEL_FALLBACK.to_owned()),
            username: chat.username.clone(),
            chat_id: Some(chat.id.0),
        }),
    }
}

pub fn label(origin: &ForwardOrigin) -> String {
    let preposition = if origin.from_chat { "из" } else { "от" };
    let link = format::entity_link(
        Some(&origin.name),
        origin.username.as_deref(),
        origin.chat_id,
        !origin.from_chat,
    );
    format!("Переслано {preposition} {link}")
}
