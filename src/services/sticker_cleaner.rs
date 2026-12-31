use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use paperplane::types::Message;

use crate::db::Database;
use crate::error::Result;
use crate::models::sticker_cleaner::StickerCleanerSettings;
use crate::services::business::{BusinessDeletion, DeliveryPolicy};
use crate::state::connections::{ConnectionRegistry, Right};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnableOutcome {
    NoConnection,
    NoDeleteRight,
    Enabled,
}

#[derive(Default)]
struct Owners {
    active: HashSet<i64>,
    skip_own: HashMap<i64, bool>,
}

pub struct StickerCleaner {
    db: Arc<Database>,
    connections: Arc<ConnectionRegistry>,
    policy: Arc<DeliveryPolicy>,
    deletion: Arc<BusinessDeletion>,
    owners: Mutex<Owners>,
}

impl StickerCleaner {
    pub fn new(
        db: Arc<Database>,
        connections: Arc<ConnectionRegistry>,
        policy: Arc<DeliveryPolicy>,
        deletion: Arc<BusinessDeletion>,
    ) -> Self {
        Self {
            db,
            connections,
            policy,
            deletion,
            owners: Mutex::default(),
        }
    }

    fn owners(&self) -> MutexGuard<'_, Owners> {
        self.owners.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub async fn settings(&self, owner_user_id: i64) -> Result<StickerCleanerSettings> {
        let stored = self.db.sticker_cleaner.get(owner_user_id).await?;
        Ok(stored.unwrap_or_else(|| StickerCleanerSettings::disabled(owner_user_id)))
    }

    pub fn owner_can_delete_messages(&self, owner_user_id: i64) -> bool {
        self.connections
            .user_has_right(owner_user_id, Right::DeleteAllMessages)
    }

    pub async fn enable(&self, owner_user_id: i64) -> Result<EnableOutcome> {
        if !self.connections.has_saved_connection(owner_user_id) {
            return Ok(EnableOutcome::NoConnection);
        }
        if !self.owner_can_delete_messages(owner_user_id) {
            return Ok(EnableOutcome::NoDeleteRight);
        }
        self.db
            .sticker_cleaner
            .set_enabled(owner_user_id, true)
            .await?;
        self.owners().active.insert(owner_user_id);
        Ok(EnableOutcome::Enabled)
    }

    pub async fn disable(&self, owner_user_id: i64) -> Result<()> {
        self.db
            .sticker_cleaner
            .set_enabled(owner_user_id, false)
            .await?;
        self.owners().active.remove(&owner_user_id);
        Ok(())
    }

    pub async fn toggle_skip_own(&self, owner_user_id: i64) -> Result<bool> {
        let updated = !self.skip_own(owner_user_id).await?;
        self.set_skip_own(owner_user_id, updated).await?;
        Ok(updated)
    }

    async fn set_skip_own(&self, owner_user_id: i64, updated: bool) -> Result<()> {
        self.db
            .sticker_cleaner
            .set_skip_own(owner_user_id, updated)
            .await?;
        self.owners().skip_own.insert(owner_user_id, updated);
        Ok(())
    }

    async fn skip_own(&self, owner_user_id: i64) -> Result<bool> {
        if let Some(cached) = self.owners().skip_own.get(&owner_user_id) {
            return Ok(*cached);
        }
        let skip_own = self.settings(owner_user_id).await?.skip_own;
        self.owners().skip_own.insert(owner_user_id, skip_own);
        Ok(skip_own)
    }

    pub async fn restore(&self) -> Result<()> {
        let active: HashSet<i64> = self
            .db
            .sticker_cleaner
            .enabled()
            .await?
            .into_iter()
            .map(|settings| settings.owner_user_id)
            .collect();
        if !active.is_empty() {
            tracing::info!("Sticker cleaner restored for {} owner(s)", active.len());
        }
        *self.owners() = Owners {
            active,
            skip_own: HashMap::new(),
        };
        Ok(())
    }

    pub fn forget_user(&self, owner: i64) {
        let mut owners = self.owners();
        owners.active.remove(&owner);
        owners.skip_own.remove(&owner);
    }

    pub fn stop(&self) {
        *self.owners() = Owners::default();
    }

    pub async fn maybe_delete(
        &self,
        message: &Message,
        owner_user_id: Option<i64>,
        is_owner_message: bool,
    ) -> Result<bool> {
        let Some(owner_user_id) = owner_user_id else {
            return Ok(false);
        };
        if message.sticker.is_none() || !self.owners().active.contains(&owner_user_id) {
            return Ok(false);
        }
        if is_owner_message && self.skip_own(owner_user_id).await? {
            return Ok(false);
        }
        if !self.policy.owner_may_receive(owner_user_id).await? {
            return Ok(false);
        }
        let connection_id = message
            .business_connection_id
            .as_deref()
            .unwrap_or_default();
        if !self
            .deletion
            .delete(connection_id, message.chat.id.0, message.message_id)
            .await?
        {
            return Ok(false);
        }
        self.db.sticker_cleaner.count_removal(owner_user_id).await?;
        Ok(true)
    }
}
