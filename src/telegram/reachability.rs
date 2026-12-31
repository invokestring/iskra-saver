use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use lru::LruCache;
use paperplane::Bot;
use paperplane::types::{ChatAction, ChatId};

use crate::db::Database;
use crate::error::{Result, TelegramFailure};
use crate::util::limits::KeyedLocks;
use crate::util::time::Timestamp;

const KNOWN_STATE_LIMIT: NonZeroUsize = NonZeroUsize::new(50_000).expect("non-zero cache size");
const AUDIT_STEP_DELAY: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Subject {
    User(i64),
    PrivateChat(i64),
}

impl Subject {
    const fn peer_id(self) -> i64 {
        match self {
            Self::User(id) | Self::PrivateChat(id) => id,
        }
    }
}

pub struct Reachability {
    db: Arc<Database>,
    known: Mutex<LruCache<i64, bool>>,
    writes: KeyedLocks<i64>,
}

impl Reachability {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            known: Mutex::new(LruCache::new(KNOWN_STATE_LIMIT)),
            writes: KeyedLocks::new(),
        }
    }

    pub fn forget_user(&self, user_id: i64) {
        self.known().pop(&user_id);
    }

    pub async fn mark_reachable_user(&self, user_id: i64) {
        self.record(Subject::User(user_id), false).await;
    }

    pub async fn mark_blocked_user(&self, user_id: i64) {
        self.record(Subject::User(user_id), true).await;
    }

    pub async fn mark_reachable_chat(&self, chat_id: i64) {
        self.record(Subject::PrivateChat(chat_id), false).await;
    }

    pub async fn mark_blocked_chat(&self, chat_id: i64) {
        self.record(Subject::PrivateChat(chat_id), true).await;
    }

    pub async fn audit_unknown(&self, bot: &Bot) -> Result<()> {
        for profile in self.db.users.private_profiles().await? {
            let Some(chat_id) = profile
                .private_chat_id
                .filter(|_| profile.bot_blocked.is_none())
            else {
                continue;
            };
            if self.known().contains(&profile.user_id) {
                continue;
            }
            match bot
                .send_chat_action(ChatId(chat_id), ChatAction::Typing)
                .await
            {
                Ok(_) => self.mark_reachable_user(profile.user_id).await,
                Err(error) if error.is_bot_blocked() => {
                    self.mark_blocked_user(profile.user_id).await
                }
                Err(error) => tracing::warn!(
                    "Blocked-status audit failed for user {}: {error}",
                    profile.user_id
                ),
            }
            tokio::time::sleep(AUDIT_STEP_DELAY).await;
        }
        Ok(())
    }

    async fn record(&self, subject: Subject, blocked: bool) {
        let id = subject.peer_id();
        if self.known().get(&id) == Some(&blocked) {
            return;
        }
        let _write = self.writes.hold(id).await;
        {
            let mut known = self.known();
            if known.get(&id) == Some(&blocked) {
                return;
            }
            known.pop(&id);
        }
        let now = Timestamp::now();
        let outcome = match subject {
            Subject::User(user_id) => self.db.users.set_blocked_state(user_id, blocked, now).await,
            Subject::PrivateChat(chat_id) => {
                self.db
                    .users
                    .set_blocked_state_by_chat(chat_id, blocked, now)
                    .await
            }
        };
        match outcome {
            Ok(true) => {
                self.known().put(id, blocked);
            }
            Ok(false) => {}
            Err(error) => tracing::warn!("Could not record reachability of {subject:?}: {error}"),
        }
    }

    fn known(&self) -> std::sync::MutexGuard<'_, LruCache<i64, bool>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
