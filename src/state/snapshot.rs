use std::sync::Arc;

use paperplane::types::MessageEntity;

use crate::util::time::Timestamp;

pub const UNKNOWN_CONTENT: &str = "[неизвестный тип]";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ContentKind {
    Photo,
    Video,
    Voice,
    VideoNote,
    Audio,
    Animation,
    Sticker,
    Document,
    Contact,
    Location,
    Poll,
    Text,
    #[default]
    Unknown,
}

impl ContentKind {
    pub fn is_log_media(self) -> bool {
        matches!(
            self,
            Self::Photo
                | Self::Video
                | Self::Audio
                | Self::Voice
                | Self::Document
                | Self::Animation
        )
    }

    pub fn is_savable_media(self) -> bool {
        self.is_log_media() || matches!(self, Self::Sticker | Self::VideoNote)
    }

    pub fn is_captioned(self) -> bool {
        matches!(
            self,
            Self::Photo
                | Self::Video
                | Self::Audio
                | Self::Voice
                | Self::Document
                | Self::Animation
                | Self::VideoNote
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatPhotoState {
    pub file_id: Option<String>,
    pub file_unique_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForwardOrigin {
    pub from_chat: bool,
    pub name: String,
    pub username: Option<String>,
    pub chat_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageSnapshot {
    pub business_connection_id: Arc<str>,
    pub owner_user_id: Option<i64>,
    pub chat_id: i64,
    pub message_id: i64,
    pub sender_name: String,
    pub sender_user_id: Option<i64>,
    pub sender_username: Option<String>,
    pub is_owner_message: bool,
    pub date: Timestamp,
    pub edit_date: Option<Timestamp>,
    pub content: ContentKind,
    pub description: String,
    pub text: Option<String>,
    pub caption: Option<String>,
    pub text_entities: Vec<MessageEntity>,
    pub caption_entities: Vec<MessageEntity>,
    pub file_id: Option<String>,
    pub file_name: Option<String>,
    pub sticker_emoji: Option<String>,
    pub sticker_set_name: Option<String>,
    pub forward_origin: Option<ForwardOrigin>,
    pub media_group_id: Option<String>,
}

impl MessageSnapshot {
    pub fn key(&self) -> MessageKey {
        MessageKey {
            chat: ChatKey {
                connection_id: Arc::clone(&self.business_connection_id),
                chat_id: self.chat_id,
            },
            message_id: self.message_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MessageKey {
    pub chat: ChatKey,
    pub message_id: i64,
}

impl MessageKey {
    pub fn new(connection_id: &str, chat_id: i64, message_id: i64) -> Self {
        Self {
            chat: ChatKey::new(connection_id, chat_id),
            message_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChatKey {
    pub connection_id: Arc<str>,
    pub chat_id: i64,
}

impl ChatKey {
    pub fn new(connection_id: &str, chat_id: i64) -> Self {
        Self {
            connection_id: Arc::from(connection_id),
            chat_id,
        }
    }
}
