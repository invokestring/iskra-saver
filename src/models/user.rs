use serde::{Deserialize, Serialize};

use crate::util::time::Timestamp;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserProfile {
    pub user_id: i64,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub private_chat_id: Option<i64>,
    pub is_premium: Option<bool>,
    pub bot_blocked: Option<bool>,
    pub bot_blocked_at: Option<Timestamp>,
    pub blocked_checked_at: Option<Timestamp>,
    pub subscribed: Option<bool>,
    pub subscription_notice_at: Option<Timestamp>,
    pub registered_at: Timestamp,
    pub last_seen_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserIdentity {
    pub user_id: i64,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub is_premium: bool,
}

impl UserIdentity {
    pub fn of(user: &paperplane::types::User) -> Self {
        Self {
            user_id: user.id.0,
            username: user.username.clone(),
            first_name: Some(user.first_name.clone()),
            last_name: user.last_name.clone(),
            is_premium: user.is_premium,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandStat {
    pub user_id: i64,
    pub command: String,
    pub usage_count: u64,
    pub first_used_at: Timestamp,
    pub last_used_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BroadcastTarget {
    pub user_id: i64,
    pub chat_id: i64,
    pub username: Option<String>,
}
