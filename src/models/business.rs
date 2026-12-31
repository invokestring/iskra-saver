use serde::{Deserialize, Serialize};

use crate::util::time::Timestamp;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionRecord {
    pub connection_id: String,
    pub user_id: i64,
    pub user_chat_id: i64,
    pub user_name: String,
    pub connected_at: Timestamp,
    pub can_reply: bool,
    pub can_delete_all_messages: bool,
    pub can_delete_sent_messages: bool,
    pub can_edit_name: bool,
    pub can_view_gifts_and_stars: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatControl {
    pub connection_id: String,
    pub chat_id: i64,
    pub muted: bool,
}
