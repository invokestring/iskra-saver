mod content;
pub mod forward;
pub mod render;
pub mod sender;

use paperplane::types::Message;

use crate::state::connections::ConnectionRegistry;
use crate::state::snapshot::MessageSnapshot;
use crate::util::time::Timestamp;

pub fn build(message: &Message, connections: &ConnectionRegistry) -> MessageSnapshot {
    let connection_id = message
        .business_connection_id
        .as_deref()
        .unwrap_or_default();
    let forward_origin = forward::extract(message);
    let prefix = forward_origin
        .as_ref()
        .map(|origin| format!("{} | ", forward::label(origin)))
        .unwrap_or_default();
    let content = content::describe(message, &prefix);
    let author_id = sender::sender_id(message);
    let owner_user_id = connections.owner_of(connection_id);
    MessageSnapshot {
        owner_user_id,
        is_owner_message: author_id.is_some() && author_id == owner_user_id,
        business_connection_id: connection_id.into(),
        chat_id: message.chat.id.0,
        message_id: message.message_id,
        sender_name: sender::sender_name(message),
        sender_user_id: author_id,
        sender_username: sender::sender_username(message).map(str::to_owned),
        date: Timestamp::from_unix(message.date.0),
        edit_date: message.edit_date.map(|date| Timestamp::from_unix(date.0)),
        content: content.kind,
        description: content.description,
        text: content.text,
        caption: message.caption.clone(),
        text_entities: content.text_entities,
        caption_entities: message.caption_entities.clone(),
        file_id: content.file_id,
        file_name: content.file_name,
        sticker_emoji: content.sticker_emoji,
        sticker_set_name: content.sticker_set_name,
        forward_origin,
        media_group_id: message.media_group_id.clone(),
    }
}
