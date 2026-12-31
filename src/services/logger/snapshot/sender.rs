use paperplane::types::Message;

use crate::ui::format;

const CHAT_FALLBACK: &str = "Чат";

pub fn sender_id(message: &Message) -> Option<i64> {
    message.from.as_ref().map(|user| user.id.0)
}

pub fn sender_username(message: &Message) -> Option<&str> {
    message
        .from
        .as_ref()
        .and_then(|user| user.username.as_deref())
}

pub fn sender_name(message: &Message) -> String {
    if let Some(user) = &message.from {
        return format::user_full_name(user);
    }
    if let Some(chat) = &message.sender_chat {
        return chat
            .title
            .clone()
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| CHAT_FALLBACK.to_owned());
    }
    format::chat_title(&message.chat).unwrap_or_else(|| format::DEFAULT_PERSON.to_owned())
}

pub fn actor_link(message: &Message) -> String {
    format::entity_link(
        Some(&sender_name(message)),
        sender_username(message),
        sender_id(message),
        true,
    )
}
