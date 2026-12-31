use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use lru::LruCache;

use crate::db::Database;
use crate::error::Result;

const MUTE_CACHE_LIMIT: NonZeroUsize = NonZeroUsize::new(20_000).expect("non-zero cache size");

type ChatSlot = (String, i64);

pub struct MutedChats {
    db: Arc<Database>,
    cache: Mutex<LruCache<ChatSlot, bool>>,
}

impl MutedChats {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            cache: Mutex::new(LruCache::new(MUTE_CACHE_LIMIT)),
        }
    }

    fn cache(&self) -> MutexGuard<'_, LruCache<ChatSlot, bool>> {
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub async fn is_muted(&self, connection_id: &str, chat_id: i64) -> Result<bool> {
        let slot = (connection_id.to_owned(), chat_id);
        if let Some(muted) = self.cache().get(&slot) {
            return Ok(*muted);
        }
        let muted = self.db.connections.is_muted(connection_id, chat_id).await?;
        self.cache().put(slot, muted);
        Ok(muted)
    }

    pub async fn toggle(&self, connection_id: &str, chat_id: i64) -> Result<bool> {
        let muted = !self.is_muted(connection_id, chat_id).await?;
        self.db
            .connections
            .set_muted(connection_id, chat_id, muted)
            .await?;
        self.cache().put((connection_id.to_owned(), chat_id), muted);
        Ok(muted)
    }

    pub fn forget_connection(&self, connection_id: &str) {
        let mut cache = self.cache();
        let stale: Vec<ChatSlot> = cache
            .iter()
            .filter(|(slot, _)| slot.0 == connection_id)
            .map(|(slot, _)| slot.clone())
            .collect();
        for slot in stale {
            cache.pop(&slot);
        }
    }
}
