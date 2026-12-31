use serde::{Deserialize, Serialize};

use crate::util::time::Timestamp;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerSettings {
    pub owner_user_id: i64,
    pub enabled: bool,
    pub timezone_id: Option<String>,
    pub timezone_label: Option<String>,
    pub format_key: Option<String>,
    pub position_key: Option<String>,
    pub base_first_name: Option<String>,
    pub base_last_name: Option<String>,
    pub configured_at: Option<Timestamp>,
}

impl TimerSettings {
    pub fn is_configured(&self) -> bool {
        self.timezone_id.is_some() && self.format_key.is_some()
    }
}
