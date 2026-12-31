use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;

use crate::util::time::Timestamp;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountRecord {
    pub owner_user_id: i64,
    pub onliner_enabled: bool,
    pub session: Option<ByteBuf>,
    pub phone_mask: Option<String>,
    pub account_user_id: Option<i64>,
    pub account_label: Option<String>,
    pub configured_at: Option<Timestamp>,
}

impl AccountRecord {
    pub fn is_authorized(&self) -> bool {
        self.session.is_some()
    }
}
