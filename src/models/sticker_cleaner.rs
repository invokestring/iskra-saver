use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StickerCleanerSettings {
    pub owner_user_id: i64,
    pub enabled: bool,
    pub skip_own: bool,
    pub removed: u64,
}

impl StickerCleanerSettings {
    pub const fn disabled(owner_user_id: i64) -> Self {
        Self {
            owner_user_id,
            enabled: false,
            skip_own: true,
            removed: 0,
        }
    }
}
