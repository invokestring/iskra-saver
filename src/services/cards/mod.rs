mod rules;
mod schedule;

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::util::limits::KeyedLocks;
use tokio::sync::{Mutex as AsyncMutex, Semaphore};

use crate::db::{Database, NewCard};
use crate::error::{Error, Result};
use crate::models::cards::CardTarget;
use crate::mtproto::{CommandResult, LiveSession, ReplyFilter};
use crate::runtime::tasks::TaskSupervisor;
use crate::services::account::AccountService;
use crate::services::business::DeliveryPolicy;
use crate::services::zones::OwnerZones;
use crate::state::message_store::MessageStore;
use crate::telegram::delivery::Delivery;
use crate::util::chat_refs;

pub use rules::{is_blocked_target, normalize_command, parse_interval};

const MAX_TARGETS_PER_OWNER: usize = 20;
const DETECT_REPLY_TIMEOUT: Duration = Duration::from_secs(10);
const PARALLELISM: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CardSetupError {
    #[error("account is required")]
    AccountRequired,
    #[error("chat reference is invalid")]
    InvalidChat,
    #[error("chat is not allowed")]
    BlockedTarget,
    #[error("too many card targets")]
    TargetLimit,
    #[error("card target already exists")]
    Duplicate,
    #[error("card target not found")]
    NotFound,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DetectedCommand {
    pub command: String,
    pub result: CommandResult,
}

pub struct CardDeps {
    pub db: Arc<Database>,
    pub messages: Arc<MessageStore>,
    pub account: Arc<AccountService>,
    pub policy: Arc<DeliveryPolicy>,
    pub delivery: Arc<Delivery>,
    pub zones: Arc<OwnerZones>,
    pub tasks: Arc<TaskSupervisor>,
}

pub struct CardService {
    db: Arc<Database>,
    messages: Arc<MessageStore>,
    account: Arc<AccountService>,
    policy: Arc<DeliveryPolicy>,
    delivery: Arc<Delivery>,
    zones: Arc<OwnerZones>,
    tasks: Arc<TaskSupervisor>,
    in_flight: Mutex<HashSet<u64>>,
    attempts: Arc<Semaphore>,
    creation: AsyncMutex<()>,
    owner_setup: KeyedLocks<i64>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub type Setup<T> = std::result::Result<T, CardSetupError>;

impl CardService {
    pub fn new(deps: CardDeps) -> Self {
        Self {
            db: deps.db,
            messages: deps.messages,
            account: deps.account,
            policy: deps.policy,
            delivery: deps.delivery,
            zones: deps.zones,
            tasks: deps.tasks,
            in_flight: Mutex::default(),
            attempts: Arc::new(Semaphore::new(PARALLELISM)),
            creation: AsyncMutex::new(()),
            owner_setup: KeyedLocks::new(),
        }
    }

    pub async fn targets(&self, owner_user_id: i64) -> Result<Vec<CardTarget>> {
        self.db.cards.of_owner(owner_user_id).await
    }

    pub async fn get(&self, owner_user_id: i64, target_id: u64) -> Result<Option<CardTarget>> {
        let mut target = self.db.cards.get(owner_user_id, target_id).await?;
        if let Some(target) = &mut target {
            let reply = target
                .last_attempt_at
                .and_then(|at| self.messages.card_reply(owner_user_id, target_id, at));
            target.last_result = reply.or_else(|| {
                target
                    .last_result
                    .take()
                    .filter(|s| schedule::public_status(s))
            });
        }
        Ok(target)
    }

    async fn require_account(&self, owner_user_id: i64) -> Result<Option<CardSetupError>> {
        Ok((!self.account.has_session(owner_user_id).await?)
            .then_some(CardSetupError::AccountRequired))
    }

    pub async fn prepare_chat(
        &self,
        owner_user_id: i64,
        raw_chat_ref: &str,
    ) -> Result<Setup<String>> {
        if let Some(rejection) = self.require_account(owner_user_id).await? {
            return Ok(Err(rejection));
        }
        if is_blocked_target(raw_chat_ref) {
            return Ok(Err(CardSetupError::BlockedTarget));
        }
        Ok(chat_refs::normalize(raw_chat_ref).ok_or(CardSetupError::InvalidChat))
    }

    async fn creation_rejection(
        &self,
        owner_user_id: i64,
        chat_ref: &str,
        command: &str,
    ) -> Result<Option<CardSetupError>> {
        if is_blocked_target(chat_ref) {
            return Ok(Some(CardSetupError::BlockedTarget));
        }
        if let Some(rejection) = self.require_account(owner_user_id).await? {
            return Ok(Some(rejection));
        }
        let targets = self.targets(owner_user_id).await?;
        if targets.len() >= MAX_TARGETS_PER_OWNER {
            return Ok(Some(CardSetupError::TargetLimit));
        }
        let duplicate = targets.iter().any(|target| {
            target.chat_ref.eq_ignore_ascii_case(chat_ref) && target.command == command
        });
        Ok(duplicate.then_some(CardSetupError::Duplicate))
    }

    pub async fn create_target(
        self: &Arc<Self>,
        owner_user_id: i64,
        chat_ref: &str,
        command: &str,
        interval: Duration,
        probe: Option<DetectedCommand>,
    ) -> Result<Setup<CardTarget>> {
        let creation = self.owner_setup.hold(owner_user_id).await;
        if let Some(rejection) = self
            .creation_rejection(owner_user_id, chat_ref, command)
            .await?
        {
            return Ok(Err(rejection));
        }
        self.account.ensure_running(owner_user_id).await?;
        let target = self
            .insert(owner_user_id, chat_ref, command, interval)
            .await?;
        drop(creation);
        let applied = match probe {
            Some(probe) => {
                self.apply_result(&target, &probe.result, crate::util::time::Timestamp::now())
                    .await
            }
            None => Ok(()),
        };
        lock(&self.in_flight).remove(&target.id);
        applied?;
        self.ensure_scheduler();
        let stored = self.get(owner_user_id, target.id).await?.unwrap_or(target);
        Ok(Ok(stored))
    }

    async fn insert(
        &self,
        owner_user_id: i64,
        chat_ref: &str,
        command: &str,
        interval: Duration,
    ) -> Result<CardTarget> {
        let _creation = self.creation.lock().await;
        let card = NewCard {
            chat_ref,
            title: None,
            command,
            interval_seconds: rules::clamp_interval(interval).as_secs(),
        };
        let target = self
            .db
            .cards
            .create(owner_user_id, card)
            .await?
            .ok_or_else(|| Error::invalid("created card target is missing"))?;
        lock(&self.in_flight).insert(target.id);
        Ok(target)
    }

    pub async fn toggle(
        self: &Arc<Self>,
        owner_user_id: i64,
        target_id: u64,
        enabled: bool,
    ) -> Result<Setup<CardTarget>> {
        let Some(existing) = self.get(owner_user_id, target_id).await? else {
            return Ok(Err(CardSetupError::NotFound));
        };
        if existing.enabled == enabled {
            return Ok(Ok(existing));
        }
        if enabled && let Some(rejection) = self.require_account(owner_user_id).await? {
            return Ok(Err(rejection));
        }
        self.db
            .cards
            .set_enabled(owner_user_id, target_id, enabled)
            .await?;
        if enabled {
            self.account.ensure_running(owner_user_id).await?;
            self.ensure_scheduler();
        } else {
            self.account.release_if_idle(owner_user_id).await;
        }
        let stored = self.get(owner_user_id, target_id).await?;
        Ok(stored.ok_or(CardSetupError::NotFound))
    }

    pub async fn delete(&self, owner_user_id: i64, target_id: u64) -> Result<()> {
        self.db.cards.delete(owner_user_id, target_id).await?;
        self.messages.forget_card_reply(owner_user_id, target_id);
        self.account.release_if_idle(owner_user_id).await;
        Ok(())
    }

    pub async fn detect_command(
        &self,
        owner_user_id: i64,
        chat_ref: &str,
    ) -> Option<DetectedCommand> {
        self.account
            .with_borrowed(owner_user_id, |live| async move {
                probe_known_commands(&*live?, chat_ref).await
            })
            .await
    }

    pub async fn restore(self: &Arc<Self>) -> Result<()> {
        if !self.db.cards.enabled().await?.is_empty() {
            self.ensure_scheduler();
        }
        Ok(())
    }
}

async fn probe_known_commands(live: &LiveSession, chat_ref: &str) -> Option<DetectedCommand> {
    for candidate in rules::KNOWN_COMMANDS {
        let accept: ReplyFilter = Arc::new(rules::is_card_bot_reply);
        match live
            .send_command(chat_ref, candidate, DETECT_REPLY_TIMEOUT, accept)
            .await
        {
            Ok(result)
                if result
                    .reply_text
                    .as_deref()
                    .is_some_and(rules::is_card_bot_reply) =>
            {
                return Some(DetectedCommand {
                    command: candidate.to_owned(),
                    result,
                });
            }
            Ok(_) => {}
            Err(error) => tracing::debug!("Command detection probe failed: {error}"),
        }
    }
    None
}
