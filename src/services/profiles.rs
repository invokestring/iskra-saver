use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use lru::LruCache;
use paperplane::types::User;

use crate::db::Database;
use crate::error::Result;
use crate::models::user::UserIdentity;
use crate::state::connections::ConnectionRegistry;
use crate::telegram::delivery::Delivery;
use crate::telegram::reachability::Reachability;
use crate::ui::texts;
use crate::util::limits::KeyedLocks;

const SEEN_REFRESH: Duration = Duration::from_secs(300);
const SEEN_LIMIT: NonZeroUsize = NonZeroUsize::new(20_000).expect("non-zero cache size");

struct Sighting {
    identity: UserIdentity,
    private_chat_id: Option<i64>,
    synced_at: Instant,
}

pub struct UserProfiles {
    db: Arc<Database>,
    delivery: Arc<Delivery>,
    reachability: Arc<Reachability>,
    connections: Arc<ConnectionRegistry>,
    seen: Mutex<LruCache<i64, Sighting>>,
    writes: KeyedLocks<i64>,
}

impl UserProfiles {
    pub fn new(
        db: Arc<Database>,
        delivery: Arc<Delivery>,
        reachability: Arc<Reachability>,
        connections: Arc<ConnectionRegistry>,
    ) -> Self {
        Self {
            db,
            delivery,
            reachability,
            connections,
            seen: Mutex::new(LruCache::new(SEEN_LIMIT)),
            writes: KeyedLocks::new(),
        }
    }

    pub async fn sync(&self, user: &User, private_chat_id: Option<i64>) -> Result<()> {
        self.sync_profile(user, private_chat_id, None).await
    }

    pub(super) async fn sync_profile(
        &self,
        user: &User,
        private_chat_id: Option<i64>,
        subscribed: Option<bool>,
    ) -> Result<()> {
        let user_id = user.id.0;
        if subscribed.is_none() && self.is_fresh(user, private_chat_id) {
            return Ok(());
        }
        let write = self.writes.hold(user_id).await;
        if self.is_fresh(user, private_chat_id) {
            if let Some(value) = subscribed {
                self.db.users.set_subscribed(user_id, value).await?;
            }
            return Ok(());
        }
        if private_chat_id.is_none()
            && !self.connections.has_saved_connection(user_id)
            && !self
                .db
                .users
                .get(user_id)
                .await?
                .is_some_and(|profile| profile.private_chat_id.is_some())
        {
            return Ok(());
        }
        let identity = UserIdentity::of(user);
        let touched = self
            .db
            .users
            .touch(&identity, private_chat_id, subscribed)
            .await?;
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .put(
                user_id,
                Sighting {
                    identity,
                    private_chat_id: touched.current.private_chat_id,
                    synced_at: Instant::now(),
                },
            );
        drop(write);
        let premium_lost = touched
            .previous
            .as_ref()
            .is_some_and(|previous| previous.is_premium == Some(true))
            && touched.current.is_premium == Some(false);
        if premium_lost
            && let Some(chat_id) = touched.current.private_chat_id
            && self.connections.has_active_connection(user_id)
            && let Err(error) = Box::pin(self.delivery.send_screen(
                chat_id,
                texts::PREMIUM_EXPIRED_TEXT,
                None,
                None,
            ))
            .await
        {
            tracing::warn!("Failed to notify chat {chat_id} about lost premium: {error}");
        }
        Ok(())
    }

    pub async fn erase_owner(&self, owner: i64) -> Result<bool> {
        let _write = self.writes.hold(owner).await;
        if !self.db.maintenance.erase_owner(owner).await? {
            return Ok(false);
        }
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop(&owner);
        self.reachability.forget_user(owner);
        Ok(true)
    }

    pub async fn register_private(&self, user: &User, chat_id: i64) -> Result<()> {
        self.sync(user, Some(chat_id)).await?;
        self.reachability.mark_reachable_user(user.id.0).await;
        Ok(())
    }

    pub async fn record_command(&self, user_id: i64, command: &str) -> Result<()> {
        self.db.commands.record_usage(user_id, command).await
    }

    fn is_fresh(&self, user: &User, private_chat_id: Option<i64>) -> bool {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.get(&user.id.0).is_some_and(|sighting| {
            sighting.identity.first_name.as_ref() == Some(&user.first_name)
                && sighting.identity.last_name == user.last_name
                && sighting.identity.username == user.username
                && sighting.identity.is_premium == user.is_premium
                && private_chat_id.is_none_or(|id| sighting.private_chat_id == Some(id))
                && sighting.synced_at.elapsed() < SEEN_REFRESH
        })
    }
}
