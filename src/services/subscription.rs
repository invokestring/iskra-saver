use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use lru::LruCache;
use paperplane::types::{ChatMember, Recipient, User, UserId};

use super::profiles::UserProfiles;
use crate::config;
use crate::db::Database;
use crate::error::{Result, TelegramFailure};
use crate::telegram::delivery::Delivery;
use crate::telegram::reachability::Reachability;
use crate::telegram::screen_media::ScreenMedia;
use crate::ui::{keyboards, texts};
use crate::util::limits::{ExpiringSet, KeyedLocks};
use crate::util::time::{Timestamp, minutes};

const CACHED_FRESHNESS: Duration = minutes(5);
const RECHECK_FRESHNESS: Duration = Duration::from_secs(10);
const NOTICE_REPEAT_INTERVAL: Duration = minutes(1);
const CACHE_LIMIT: NonZeroUsize = NonZeroUsize::new(20_000).expect("non-zero cache size");

#[derive(Clone, Copy)]
struct Check {
    subscribed: Option<bool>,
    checked_at: Instant,
    confirmed: bool,
}

impl Check {
    fn is_fresh(self, negative_ttl: Duration) -> bool {
        let ttl = if !self.confirmed {
            RECHECK_FRESHNESS
        } else if self.subscribed == Some(true) {
            CACHED_FRESHNESS
        } else {
            negative_ttl
        };
        self.checked_at.elapsed() < ttl
    }
}

fn membership(member: &ChatMember) -> (bool, Option<&User>) {
    match member {
        ChatMember::Owner(member) => (true, Some(&member.user)),
        ChatMember::Administrator(member) => (true, Some(&member.user)),
        ChatMember::Member(member) => (true, Some(&member.user)),
        ChatMember::Restricted(member) => (member.is_member, Some(&member.user)),
        ChatMember::Left(member) => (false, Some(&member.user)),
        ChatMember::Banned(member) => (false, Some(&member.user)),
        _ => (false, None),
    }
}

pub struct SubscriptionGate {
    db: Arc<Database>,
    delivery: Arc<Delivery>,
    reachability: Arc<Reachability>,
    profiles: Arc<UserProfiles>,
    checks: Mutex<LruCache<i64, Check>>,
    refreshes: KeyedLocks<i64>,
    notices: ExpiringSet<i64>,
}

impl SubscriptionGate {
    pub fn new(
        db: Arc<Database>,
        delivery: Arc<Delivery>,
        reachability: Arc<Reachability>,
        profiles: Arc<UserProfiles>,
    ) -> Self {
        Self {
            db,
            delivery,
            reachability,
            profiles,
            checks: Mutex::new(LruCache::new(CACHE_LIMIT)),
            refreshes: KeyedLocks::new(),
            notices: ExpiringSet::new(NOTICE_REPEAT_INTERVAL, CACHE_LIMIT.get()),
        }
    }

    pub(super) fn forget_user(&self, user_id: i64) {
        self.checks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop(&user_id);
        self.notices.remove(&user_id);
    }

    pub async fn current(
        &self,
        user_id: i64,
        private_chat_id: Option<i64>,
    ) -> Result<Option<bool>> {
        if let Some(check) = self
            .cached(user_id)
            .filter(|check| check.is_fresh(RECHECK_FRESHNESS))
        {
            return Ok(check.subscribed);
        }
        self.refresh(user_id, private_chat_id).await
    }

    pub async fn state(&self, user_id: i64) -> Result<Option<bool>> {
        if let Some(check) = self
            .cached(user_id)
            .filter(|check| check.is_fresh(CACHED_FRESHNESS))
        {
            return Ok(check.subscribed);
        }
        self.refresh(user_id, None).await
    }

    pub async fn refresh(
        &self,
        user_id: i64,
        private_chat_id: Option<i64>,
    ) -> Result<Option<bool>> {
        let requested_at = Instant::now();
        let _guard = self.refreshes.hold(user_id).await;
        let previous = self.cached(user_id);
        if let Some(check) = previous.filter(|check| check.checked_at >= requested_at) {
            return Ok(check.subscribed);
        }
        let member = self
            .delivery
            .bot()
            .get_chat_member(
                Recipient::username(config::get().channel_username.as_str()),
                UserId(user_id),
            )
            .await;
        let confirmed = member.is_ok();
        let subscribed = match member {
            Ok(member) => {
                let (subscribed, member_user) = membership(&member);
                if let Some(user) = member_user.filter(|user| user.id.0 == user_id) {
                    self.profiles
                        .sync_profile(user, private_chat_id, Some(subscribed))
                        .await?;
                } else {
                    self.db.users.set_subscribed(user_id, subscribed).await?;
                }
                Some(subscribed)
            }
            Err(error) => {
                tracing::warn!("Failed to check required channel subscription: {error}");
                match previous {
                    Some(check) => check.subscribed,
                    None => self
                        .db
                        .users
                        .get(user_id)
                        .await?
                        .and_then(|profile| profile.subscribed),
                }
            }
        };
        self.checks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .put(
                user_id,
                Check {
                    subscribed,
                    checked_at: Instant::now(),
                    confirmed,
                },
            );
        Ok(subscribed)
    }

    pub async fn send_notice(&self, user_id: i64, chat_id: i64) -> Result<()> {
        let _guard = self.refreshes.hold(user_id).await;
        if self.notices.contains(&user_id)
            || self
                .cached(user_id)
                .is_some_and(|check| check.subscribed == Some(true))
        {
            return Ok(());
        }
        let now = Timestamp::now();
        let profile = self.db.users.get(user_id).await?;
        let recently_noticed = profile
            .and_then(|profile| profile.subscription_notice_at)
            .is_some_and(|noticed_at| noticed_at.is_within(NOTICE_REPEAT_INTERVAL, now));
        if recently_noticed {
            return Ok(());
        }
        let sent = self
            .delivery
            .send_screen(
                chat_id,
                texts::REQUIRED_SUBSCRIPTION_TEXT,
                Some(ScreenMedia::RequiredSubscription),
                Some(keyboards::start::required_subscription()),
            )
            .await;
        match sent {
            Ok(_) => {
                self.notices.insert(user_id);
                self.db
                    .users
                    .set_subscription_notice_at(user_id, Timestamp::now())
                    .await
            }
            Err(error) if error.is_bot_blocked() => {
                self.reachability.mark_blocked_user(user_id).await;
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    fn cached(&self, user_id: i64) -> Option<Check> {
        self.checks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&user_id)
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_refresh_does_not_extend_cached_membership_for_five_minutes() {
        for subscribed in [None, Some(false), Some(true)] {
            let check = Check {
                subscribed,
                checked_at: Instant::now() - RECHECK_FRESHNESS,
                confirmed: false,
            };
            assert!(!check.is_fresh(CACHED_FRESHNESS));
            assert!(!check.is_fresh(RECHECK_FRESHNESS));
        }
    }

    #[test]
    fn rechecks_negative_results_earlier_for_interactive_requests() {
        let checked_at = Instant::now() - RECHECK_FRESHNESS;
        for subscribed in [None, Some(false), Some(true)] {
            let check = Check {
                subscribed,
                checked_at,
                confirmed: true,
            };
            assert_eq!(check.is_fresh(RECHECK_FRESHNESS), subscribed == Some(true));
            assert!(check.is_fresh(CACHED_FRESHNESS));
        }
    }
}
