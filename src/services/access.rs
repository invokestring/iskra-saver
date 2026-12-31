use std::hash::{BuildHasher, RandomState};
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use lru::LruCache;
use paperplane::types::User;

use super::flags::BotFlags;
use super::profiles::UserProfiles;
use super::subscription::SubscriptionGate;
use crate::config;
use crate::db::Database;
use crate::error::Result;
use crate::models::ban::BanRecord;

const BAN_MISS_TTL: Duration = Duration::from_secs(30);
const CACHE_LIMIT: NonZeroUsize = NonZeroUsize::new(20_000).expect("non-zero cache size");
type BanMisses = LruCache<i64, (u64, Instant)>;

pub enum Admission {
    Allowed,
    Banned,
    Disabled,
    SubscriptionRequired,
}

pub fn is_admin(user_id: i64) -> bool {
    user_id == config::get().admin_id
}

pub struct AccessControl {
    db: Arc<Database>,
    flags: Arc<BotFlags>,
    profiles: Arc<UserProfiles>,
    subscription: Arc<SubscriptionGate>,
    ban_misses: Mutex<BanMisses>,
    username_hash: RandomState,
}

impl AccessControl {
    pub fn new(
        db: Arc<Database>,
        flags: Arc<BotFlags>,
        profiles: Arc<UserProfiles>,
        subscription: Arc<SubscriptionGate>,
    ) -> Self {
        Self {
            db,
            flags,
            profiles,
            subscription,
            ban_misses: Mutex::new(LruCache::new(CACHE_LIMIT)),
            username_hash: RandomState::new(),
        }
    }

    pub async fn check(&self, user: &User, private_chat_id: Option<i64>) -> Result<Admission> {
        let user_id = user.id.0;
        if is_admin(user_id) {
            return Ok(Admission::Allowed);
        }
        if self
            .active_ban(Some(user_id), user.username.as_deref())
            .await?
            .is_some()
        {
            return Ok(Admission::Banned);
        }
        if private_chat_id.is_some() && !self.flags.is_bot_enabled().await? {
            return Ok(Admission::Disabled);
        }
        self.profiles.sync(user, private_chat_id).await?;
        if self.subscription.current(user_id, private_chat_id).await? == Some(true) {
            return Ok(Admission::Allowed);
        }
        if let Some(chat_id) = private_chat_id {
            self.subscription.send_notice(user_id, chat_id).await?;
        }
        Ok(Admission::SubscriptionRequired)
    }

    fn misses(&self) -> MutexGuard<'_, BanMisses> {
        self.ban_misses
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub async fn active_ban(
        &self,
        user_id: Option<i64>,
        username: Option<&str>,
    ) -> Result<Option<BanRecord>> {
        let Some(user_id) = user_id else {
            return self.db.bans.resolve_active(None, username).await;
        };
        let name = self.username_hash.hash_one(username);
        if self
            .misses()
            .peek(&user_id)
            .is_some_and(|(stored, at)| *stored == name && at.elapsed() < BAN_MISS_TTL)
        {
            return Ok(None);
        }
        let ban = self.db.bans.resolve_active(Some(user_id), username).await?;
        if ban.is_some() {
            self.misses().pop(&user_id);
        } else {
            self.misses().put(user_id, (name, Instant::now()));
        }
        Ok(ban)
    }

    pub async fn active_ban_of_known_user(&self, user_id: i64) -> Result<Option<BanRecord>> {
        if self
            .misses()
            .peek(&user_id)
            .is_some_and(|(_, at)| at.elapsed() < BAN_MISS_TTL)
        {
            return Ok(None);
        }
        let username = self
            .db
            .users
            .get(user_id)
            .await?
            .and_then(|profile| profile.username);
        self.active_ban(Some(user_id), username.as_deref()).await
    }

    pub fn forget_ban_misses(&self) {
        self.misses().clear();
    }

    pub fn forget_user(&self, user_id: i64) {
        self.misses().pop(&user_id);
        self.subscription.forget_user(user_id);
    }
}
