use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use grammers_client::InvocationError;
use grammers_client::client::UpdateStream;
use grammers_client::message::Message;
use grammers_client::peer::{Peer, User};
use grammers_client::sender::UpdatesConfiguration;
use grammers_client::session::types::PeerId;
use grammers_client::tl;
use grammers_client::update::Update;
use lru::LruCache;

use super::connection::{Connection, Credentials};
use super::errors::{AccountError, is_session_revoked};
use super::login::STEP_TIMEOUT;
use super::reply::{Reply, ReplyFilter, Waiter};
use super::session::StoredSession;
use super::targets::{ChatTarget, cached_ref, resolve};
use crate::util::limits::KeyedLocks;
use crate::util::text::log_clean;

const BLOCKED_PAGE_SIZE: i32 = 100;
const STATUS_TIMEOUT: Duration = Duration::from_secs(30);
const TARGET_CACHE_LIMIT: NonZeroUsize = NonZeroUsize::new(256).expect("non-zero target cache");

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CommandResult {
    pub reply_text: Option<String>,
    pub chat_title: Option<String>,
}

pub enum SessionEvent {
    PeerBlocked { user_id: i64, blocked: bool },
    SelfOffline,
}

pub struct LiveSession {
    pub owner_user_id: i64,
    pub account_id: i64,
    connection: Connection,
    waiters: Mutex<HashMap<i64, Waiter>>,
    chat_locks: KeyedLocks<i64>,
    targets: Mutex<LruCache<String, ChatTarget>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn step<T>(
    request: impl Future<Output = Result<T, InvocationError>>,
) -> Result<T, StepError> {
    match tokio::time::timeout(STEP_TIMEOUT, request).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(error)) => Err(StepError::Invocation(error)),
        Err(_) => Err(StepError::Timeout),
    }
}

pub enum StepError {
    Timeout,
    Invocation(InvocationError),
}

impl StepError {
    fn start_failure(&self) -> AccountError {
        match self {
            Self::Timeout => AccountError::StartTimeout,
            Self::Invocation(error) if is_session_revoked(error) => AccountError::SessionInvalid,
            Self::Invocation(_) => AccountError::ClientStart,
        }
    }
}

fn request_failure(action: &str, reference: &str) -> AccountError {
    AccountError::Request(format!("could not {action} {}", log_clean(Some(reference))))
}

impl std::fmt::Display for StepError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Timeout => formatter.write_str("request timed out"),
            Self::Invocation(error) => write!(formatter, "{error}"),
        }
    }
}

impl LiveSession {
    pub async fn connect(
        owner_user_id: i64,
        stored: &[u8],
        credentials: Credentials,
    ) -> Result<(Arc<Self>, UpdateStream), AccountError> {
        let session = StoredSession::decode(stored).map_err(|_| AccountError::SessionInvalid)?;
        let (connection, updates) = Connection::open(Arc::new(session), credentials);
        let authorized = step(connection.client.is_authorized())
            .await
            .map_err(|error| error.start_failure())?;
        if !authorized {
            return Err(AccountError::SessionInvalid);
        }
        let me = step(connection.client.get_me())
            .await
            .map_err(|error| error.start_failure())?;
        let stream = connection
            .client
            .stream_updates(updates, UpdatesConfiguration { catch_up: false })
            .await
            .map_err(|_| AccountError::ClientStart)?;
        let live = Self {
            owner_user_id,
            account_id: me.id().bare_id_unchecked(),
            connection,
            waiters: Mutex::default(),
            chat_locks: KeyedLocks::new(),
            targets: Mutex::new(LruCache::new(TARGET_CACHE_LIMIT)),
        };
        Ok((Arc::new(live), stream))
    }

    pub fn encoded_session(&self) -> Option<Vec<u8>> {
        self.connection.session.encode().ok()
    }

    pub async fn set_online(&self) -> Result<(), StepError> {
        let request = tl::functions::account::UpdateStatus { offline: false };
        match tokio::time::timeout(STATUS_TIMEOUT, self.connection.client.invoke(&request)).await {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(error)) => Err(StepError::Invocation(error)),
            Err(_) => Err(StepError::Timeout),
        }
    }

    pub async fn blocked_user_ids(&self) -> Result<HashSet<i64>, StepError> {
        let mut blocked = HashSet::new();
        let mut offset = 0;
        loop {
            let request = tl::functions::contacts::GetBlocked {
                my_stories_from: false,
                offset,
                limit: BLOCKED_PAGE_SIZE,
            };
            let entries = match step(self.connection.client.invoke(&request)).await? {
                tl::enums::contacts::Blocked::Blocked(page) => page.blocked,
                tl::enums::contacts::Blocked::Slice(page) => page.blocked,
            };
            let count = entries.len();
            blocked.extend(entries.into_iter().filter_map(
                |tl::enums::PeerBlocked::Blocked(entry)| match entry.peer_id {
                    tl::enums::Peer::User(user) => Some(user.user_id),
                    _ => None,
                },
            ));
            offset += i32::try_from(count).unwrap_or(BLOCKED_PAGE_SIZE);
            if count < usize::try_from(BLOCKED_PAGE_SIZE).unwrap_or(usize::MAX) {
                return Ok(blocked);
            }
        }
    }

    pub async fn user(&self, user_id: i64) -> Option<User> {
        let peer_ref = cached_ref(&self.connection.session, PeerId::user(user_id)?).await?;
        match step(self.connection.client.resolve_peer(peer_ref)).await {
            Ok(Peer::User(user)) => Some(user),
            Ok(_) => None,
            Err(error) => {
                tracing::debug!("Could not refresh a user for the account session: {error}");
                None
            }
        }
    }

    pub async fn next_event(
        &self,
        stream: &mut UpdateStream,
    ) -> Result<Option<SessionEvent>, InvocationError> {
        let update = stream.next().await?;
        Ok(match update {
            Update::NewMessage(message) | Update::MessageEdited(message) => {
                self.offer_reply(&message);
                None
            }
            Update::Raw(raw) => self.translate_raw(raw.raw),
            _ => None,
        })
    }

    fn translate_raw(&self, update: tl::enums::Update) -> Option<SessionEvent> {
        match update {
            tl::enums::Update::PeerBlocked(blocked) => match blocked.peer_id {
                tl::enums::Peer::User(user) => Some(SessionEvent::PeerBlocked {
                    user_id: user.user_id,
                    blocked: blocked.blocked,
                }),
                _ => None,
            },
            tl::enums::Update::UserStatus(status) if status.user_id == self.account_id => {
                matches!(status.status, tl::enums::UserStatus::Offline(_))
                    .then_some(SessionEvent::SelfOffline)
            }
            _ => None,
        }
    }

    fn offer_reply(&self, message: &Message) {
        if message.outgoing() {
            return;
        }
        let chat_id = message.peer_id().bot_api_dialog_id_unchecked();
        let mut waiters = lock(&self.waiters);
        let Some(waiter) = waiters.get_mut(&chat_id).filter(|waiter| waiter.is_open()) else {
            return;
        };
        if !(waiter.accept)(message.text()) {
            return;
        }
        if waiter.bot_sender_only
            && !matches!(message.sender(), Some(Peer::User(user)) if user.is_bot())
        {
            return;
        }
        waiter.offer(Reply::of(message));
    }

    pub fn close_waiters(&self) {
        lock(&self.waiters).clear();
    }

    async fn target(&self, reference: &str) -> Result<ChatTarget, AccountError> {
        let key = reference.trim().trim_start_matches('@').to_lowercase();
        if let Some(target) = lock(&self.targets).get(&key) {
            return Ok(target.clone());
        }
        let target = tokio::time::timeout(STEP_TIMEOUT, resolve(&self.connection, reference))
            .await
            .map_err(|_| request_failure("resolve chat", reference))??;
        lock(&self.targets).put(key, target.clone());
        Ok(target)
    }

    pub async fn send_command(
        &self,
        reference: &str,
        command: &str,
        reply_timeout: Duration,
        accept: ReplyFilter,
    ) -> Result<CommandResult, AccountError> {
        let target = self.target(reference).await?;
        let reply = self
            .exchange(&target, reference, command, accept, reply_timeout)
            .await?;
        Ok(CommandResult {
            reply_text: reply.map(|reply| reply.text),
            chat_title: target.title,
        })
    }

    async fn exchange(
        &self,
        target: &ChatTarget,
        reference: &str,
        command: &str,
        accept: ReplyFilter,
        reply_timeout: Duration,
    ) -> Result<Option<Reply>, AccountError> {
        let _chat = self.chat_locks.hold(target.chat_id).await;
        let (waiter, reply) = Waiter::new(accept, !target.is_user);
        lock(&self.waiters).insert(target.chat_id, waiter);
        let outcome = self
            .send_and_wait(target, reference, command, reply, reply_timeout)
            .await;
        lock(&self.waiters).remove(&target.chat_id);
        outcome
    }

    async fn send_and_wait(
        &self,
        target: &ChatTarget,
        reference: &str,
        command: &str,
        reply: tokio::sync::oneshot::Receiver<Reply>,
        reply_timeout: Duration,
    ) -> Result<Option<Reply>, AccountError> {
        let sent = step(self.connection.client.send_message(target.peer, command))
            .await
            .map_err(|_| request_failure("send command to", reference))?;
        if let Some(waiter) = lock(&self.waiters).get_mut(&target.chat_id) {
            waiter.start_after(sent.id());
        }
        match tokio::time::timeout(reply_timeout, reply).await {
            Ok(Ok(answer)) => Ok(Some(answer)),
            Ok(Err(_)) => Err(AccountError::NotRunning),
            Err(_) => Ok(None),
        }
    }
}
