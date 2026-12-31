use paperplane::types::MessageEntity;
use serde::{Deserialize, Serialize};

use crate::util::time::Timestamp;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResponderButton {
    pub text: String,
    pub url: String,
    pub style: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoResponderRecord {
    pub owner_user_id: i64,
    pub enabled: bool,
    pub text: Option<String>,
    pub entities_json: Option<String>,
    pub media_kind: Option<String>,
    pub media_file_id: Option<String>,
    pub buttons_json: Option<String>,
    pub configured_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ResponderContent {
    pub text: Option<String>,
    pub entities: Vec<MessageEntity>,
    pub media_kind: Option<String>,
    pub media_file_id: Option<String>,
    pub buttons: Vec<ResponderButton>,
}

impl AutoResponderRecord {
    pub fn is_configured(&self) -> bool {
        self.text.as_deref().is_some_and(|text| !text.is_empty()) || self.media_file_id.is_some()
    }

    pub fn buttons(&self) -> impl Iterator<Item = ResponderButton> {
        decode_json_list::<ResponderButton>(self.buttons_json.as_deref())
            .into_iter()
            .filter(|button| !button.text.is_empty() && !button.url.is_empty())
    }

    pub fn content(&self) -> ResponderContent {
        ResponderContent {
            text: self.text.clone(),
            entities: decode_json_list(self.entities_json.as_deref()),
            media_kind: self.media_kind.clone(),
            media_file_id: self.media_file_id.clone(),
            buttons: self.buttons().collect(),
        }
    }
}

fn decode_json_list<T: for<'de> Deserialize<'de>>(raw: Option<&str>) -> Vec<T> {
    raw.and_then(|json| serde_json::from_str(json).ok())
        .unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResponderChatState {
    pub owner_user_id: i64,
    pub connection_id: String,
    pub chat_id: i64,
    pub last_auto_reply_at: Option<Timestamp>,
    pub last_owner_message_at: Option<Timestamp>,
    pub updated_at: Timestamp,
}
