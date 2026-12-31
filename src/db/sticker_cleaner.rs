use tarant::{Client, Iter, Space, Update};

use crate::error::Result;
use crate::models::sticker_cleaner::StickerCleanerSettings;

pub struct StickerCleanerRepository {
    space: Space<StickerCleanerSettings>,
}

impl StickerCleanerRepository {
    pub(super) fn new(client: &Client) -> Self {
        Self {
            space: client.space("sticker_cleaner"),
        }
    }

    pub async fn get(&self, owner_user_id: i64) -> Result<Option<StickerCleanerSettings>> {
        Ok(self.space.get(owner_user_id).await?)
    }

    pub async fn enabled(&self) -> Result<Vec<StickerCleanerSettings>> {
        Ok(self
            .space
            .select(())
            .iterator(Iter::All)
            .await?
            .into_iter()
            .filter(|settings| settings.enabled)
            .collect())
    }

    async fn upsert(&self, fresh: StickerCleanerSettings, ops: Update) -> Result<()> {
        self.space.upsert(&fresh, ops).await?;
        Ok(())
    }

    pub async fn set_enabled(&self, owner_user_id: i64, enabled: bool) -> Result<()> {
        let fresh = StickerCleanerSettings {
            enabled,
            ..StickerCleanerSettings::disabled(owner_user_id)
        };
        self.upsert(fresh, Update::new().set("enabled", enabled))
            .await
    }

    pub async fn set_skip_own(&self, owner_user_id: i64, skip_own: bool) -> Result<()> {
        let fresh = StickerCleanerSettings {
            skip_own,
            ..StickerCleanerSettings::disabled(owner_user_id)
        };
        self.upsert(fresh, Update::new().set("skip_own", skip_own))
            .await
    }

    pub async fn count_removal(&self, owner_user_id: i64) -> Result<()> {
        let fresh = StickerCleanerSettings {
            removed: 1,
            ..StickerCleanerSettings::disabled(owner_user_id)
        };
        self.upsert(fresh, Update::new().add("removed", 1)).await
    }
}
