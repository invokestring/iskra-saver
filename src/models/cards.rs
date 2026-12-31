use serde::{Deserialize, Serialize};

use crate::util::time::Timestamp;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardTarget {
    pub id: u64,
    pub owner_user_id: i64,
    pub chat_ref: String,
    pub title: Option<String>,
    pub command: String,
    pub interval_seconds: u64,
    pub enabled: bool,
    pub next_attempt_at: Option<Timestamp>,
    pub last_attempt_at: Option<Timestamp>,
    pub last_result: Option<String>,
}

impl CardTarget {
    pub fn label(&self) -> &str {
        self.title
            .as_deref()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or(&self.chat_ref)
    }
}
