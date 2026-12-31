mod events;
mod usage;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::config::ONLINER_PING_INTERVAL;
use crate::db::{AuthorizedAccount as StoredAccount, Database};
use crate::error::{Error, Result};
use crate::models::account::AccountRecord;
use crate::mtproto::{
    AccountError, AuthorizedAccount, CodeOutcome, LiveSession, Logins, credentials,
};
use crate::runtime::tasks::{TaskSupervisor, run_periodically};
use crate::services::business::DeliveryPolicy;
use crate::util::limits::KeyedLocks;

const RESTART_DELAY: Duration = Duration::from_secs(30);
const RESTART_MAX_DELAY: Duration = Duration::from_secs(1_800);
const RESTORE_STAGGER: Duration = Duration::from_millis(50);

pub struct AccountDeps {
    pub db: Arc<Database>,
    pub policy: Arc<DeliveryPolicy>,
    pub tasks: Arc<TaskSupervisor>,
}

pub enum LoginStep {
    PasswordRequired,
    Authorized,
}

pub struct AccountService {
    db: Arc<Database>,
    policy: Arc<DeliveryPolicy>,
    tasks: Arc<TaskSupervisor>,
    logins: Logins,
    active: Mutex<HashMap<i64, Arc<LiveSession>>>,
    keep_online: Mutex<HashSet<i64>>,
    borrowers: Mutex<HashMap<i64, usize>>,
    owner_locks: KeyedLocks<i64>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn task_name(kind: &str, owner_user_id: i64) -> String {
    format!("account-{kind}:{owner_user_id}")
}

const SESSION_TASKS: [&str; 3] = ["updates", "keepalive", "blocked"];

fn is_retryable(error: &Error) -> bool {
    matches!(error, Error::Account(account) if account.is_retryable_start())
}

struct Borrow<'a> {
    service: &'a AccountService,
    owner_user_id: i64,
}

impl Drop for Borrow<'_> {
    fn drop(&mut self) {
        let mut borrowers = lock(&self.service.borrowers);
        if let Some(count) = borrowers.get_mut(&self.owner_user_id) {
            *count -= 1;
            if *count == 0 {
                borrowers.remove(&self.owner_user_id);
            }
        }
    }
}

impl AccountService {
    pub fn new(deps: AccountDeps) -> Self {
        Self {
            db: deps.db,
            policy: deps.policy,
            tasks: deps.tasks,
            logins: Logins::default(),
            active: Mutex::default(),
            keep_online: Mutex::default(),
            borrowers: Mutex::default(),
            owner_locks: KeyedLocks::new(),
        }
    }

    pub fn live(&self, owner_user_id: i64) -> Option<Arc<LiveSession>> {
        lock(&self.active).get(&owner_user_id).cloned()
    }

    pub fn is_running(&self, owner_user_id: i64) -> bool {
        lock(&self.active).contains_key(&owner_user_id)
    }

    pub async fn record(&self, owner_user_id: i64) -> Result<Option<AccountRecord>> {
        self.db.accounts.get(owner_user_id).await
    }

    pub async fn has_session(&self, owner_user_id: i64) -> Result<bool> {
        Ok(self
            .record(owner_user_id)
            .await?
            .is_some_and(|record| record.is_authorized()))
    }

    fn keeps_online(&self, owner_user_id: i64) -> bool {
        lock(&self.keep_online).contains(&owner_user_id)
    }

    fn is_borrowed(&self, owner_user_id: i64) -> bool {
        lock(&self.borrowers).contains_key(&owner_user_id)
    }

    pub async fn session_needed(&self, owner_user_id: i64) -> Result<bool> {
        Ok(self.is_borrowed(owner_user_id) || usage::of(&self.db, owner_user_id).await?.any())
    }

    pub async fn begin_login(&self, owner_user_id: i64, phone_number: &str) -> Result<()> {
        Ok(self.logins.begin(owner_user_id, phone_number).await?)
    }

    pub async fn cancel_login(&self, owner_user_id: i64) {
        self.logins.cancel(owner_user_id).await;
    }

    pub async fn complete_code(
        self: &Arc<Self>,
        owner_user_id: i64,
        code: &str,
    ) -> Result<LoginStep> {
        match self.logins.complete_code(owner_user_id, code).await? {
            CodeOutcome::PasswordRequired => Ok(LoginStep::PasswordRequired),
            CodeOutcome::Authorized(account) => {
                self.store_authorized(owner_user_id, account).await?;
                Ok(LoginStep::Authorized)
            }
        }
    }

    pub async fn complete_password(
        self: &Arc<Self>,
        owner_user_id: i64,
        password: &str,
    ) -> Result<()> {
        let account = self
            .logins
            .complete_password(owner_user_id, password)
            .await?;
        self.store_authorized(owner_user_id, account).await
    }

    async fn store_authorized(
        self: &Arc<Self>,
        owner_user_id: i64,
        account: AuthorizedAccount,
    ) -> Result<()> {
        let _owner = self.owner_locks.hold(owner_user_id).await;
        self.stop_locked(owner_user_id);
        let stored = StoredAccount {
            session: &account.session,
            phone_mask: account.masked_phone.as_deref(),
            account_user_id: Some(account.account_user_id),
            account_label: Some(&account.label),
        };
        self.db.accounts.save_session(owner_user_id, stored).await
    }

    pub async fn ensure_running(self: &Arc<Self>, owner_user_id: i64) -> Result<Arc<LiveSession>> {
        if let Some(live) = self.live(owner_user_id) {
            return Ok(live);
        }
        let _owner = self.owner_locks.hold(owner_user_id).await;
        self.start_locked(owner_user_id).await
    }

    pub async fn acquire(self: &Arc<Self>, owner_user_id: i64) -> Option<Arc<LiveSession>> {
        match self.has_session(owner_user_id).await {
            Ok(true) => {}
            Ok(false) => return None,
            Err(error) => {
                tracing::warn!("Could not read the account session of {owner_user_id}: {error}");
                return None;
            }
        }
        match self.ensure_running(owner_user_id).await {
            Ok(live) => Some(live),
            Err(error) => {
                tracing::warn!(
                    "Could not start the shared account session for {owner_user_id}: {error}"
                );
                if is_retryable(&error) {
                    self.schedule_restart(owner_user_id);
                }
                None
            }
        }
    }

    pub async fn with_borrowed<T, F, Fut>(self: &Arc<Self>, owner_user_id: i64, work: F) -> T
    where
        F: FnOnce(Option<Arc<LiveSession>>) -> Fut,
        Fut: Future<Output = T>,
    {
        let outcome = {
            *lock(&self.borrowers).entry(owner_user_id).or_insert(0) += 1;
            let _borrow = Borrow {
                service: self,
                owner_user_id,
            };
            let live = self.acquire(owner_user_id).await;
            work(live).await
        };
        self.release_if_idle(owner_user_id).await;
        outcome
    }

    pub async fn release_if_idle(&self, owner_user_id: i64) {
        match self.session_needed(owner_user_id).await {
            Ok(true) => {}
            Ok(false) => {
                let _owner = self.owner_locks.hold(owner_user_id).await;
                lock(&self.keep_online).remove(&owner_user_id);
                self.stop_locked(owner_user_id);
            }
            Err(error) => tracing::warn!(
                "Could not check whether {owner_user_id} still needs the account: {error}"
            ),
        }
    }

    pub async fn set_onliner_enabled(
        self: &Arc<Self>,
        owner_user_id: i64,
        enabled: bool,
    ) -> Result<()> {
        if enabled && !self.has_session(owner_user_id).await? {
            return self
                .db
                .accounts
                .set_onliner_enabled(owner_user_id, false)
                .await;
        }
        let _owner = self.owner_locks.hold(owner_user_id).await;
        self.db
            .accounts
            .set_onliner_enabled(owner_user_id, enabled)
            .await?;
        if !enabled {
            lock(&self.keep_online).remove(&owner_user_id);
            if !self.session_needed(owner_user_id).await? {
                self.stop_locked(owner_user_id);
            }
            return Ok(());
        }
        lock(&self.keep_online).insert(owner_user_id);
        if let Err(error) = self.start_locked(owner_user_id).await {
            lock(&self.keep_online).remove(&owner_user_id);
            self.db
                .accounts
                .set_onliner_enabled(owner_user_id, false)
                .await?;
            return Err(error);
        }
        self.restore_online(owner_user_id, "enable").await;
        Ok(())
    }

    async fn start_locked(self: &Arc<Self>, owner_user_id: i64) -> Result<Arc<LiveSession>> {
        if let Some(live) = self.live(owner_user_id) {
            return Ok(live);
        }
        let stored = self
            .record(owner_user_id)
            .await?
            .and_then(|record| record.session)
            .ok_or(AccountError::SessionMissing)?;
        let (live, stream) =
            match LiveSession::connect(owner_user_id, &stored, credentials()?).await {
                Ok(connected) => connected,
                Err(AccountError::SessionInvalid) => {
                    self.invalidate_stored_session(owner_user_id).await;
                    return Err(AccountError::SessionInvalid.into());
                }
                Err(error) => return Err(error.into()),
            };
        if let Some(session) = live.encoded_session() {
            self.db
                .accounts
                .update_session(owner_user_id, &session)
                .await?;
        }
        lock(&self.active).insert(owner_user_id, Arc::clone(&live));
        self.restore_online(owner_user_id, "startup").await;
        self.spawn_session_tasks(&live, stream);
        tracing::info!("Account session started for {owner_user_id}");
        Ok(live)
    }

    fn spawn_session_tasks(
        self: &Arc<Self>,
        live: &Arc<LiveSession>,
        stream: grammers_client::client::UpdateStream,
    ) {
        let owner_user_id = live.owner_user_id;
        let service = Arc::clone(self);
        let pumped = Arc::clone(live);
        self.tasks
            .replace(&task_name("updates", owner_user_id), async move {
                service.pump(pumped, stream).await;
                Ok(())
            });
        let service = Arc::clone(self);
        let reconciled = Arc::clone(live);
        self.tasks
            .replace(&task_name("blocked", owner_user_id), async move {
                service.reconcile_blocked(&reconciled).await
            });
        let service = Arc::clone(self);
        self.tasks
            .replace(&task_name("keepalive", owner_user_id), async move {
                let name = task_name("keepalive", owner_user_id);
                run_periodically(
                    &name,
                    ONLINER_PING_INTERVAL,
                    ONLINER_PING_INTERVAL,
                    || async {
                        service
                            .restore_online(owner_user_id, events::PERIODIC_REASON)
                            .await;
                        Ok(())
                    },
                )
                .await
            });
    }

    fn stop_locked(&self, owner_user_id: i64) {
        self.tasks.cancel(&task_name("restart", owner_user_id));
        let Some(live) = lock(&self.active).remove(&owner_user_id) else {
            return;
        };
        for kind in SESSION_TASKS {
            self.tasks.cancel(&task_name(kind, owner_user_id));
        }
        live.close_waiters();
        tracing::info!("Account session stopped for {owner_user_id}");
    }

    async fn invalidate_stored_session(&self, owner_user_id: i64) {
        lock(&self.keep_online).remove(&owner_user_id);
        match self.db.accounts.clear_session(owner_user_id).await {
            Ok(()) => tracing::info!("Removed invalid account session for {owner_user_id}"),
            Err(error) => tracing::error!(
                "Could not remove the invalid account session of {owner_user_id}: {error}"
            ),
        }
    }

    fn detach(&self, live: &Arc<LiveSession>) -> bool {
        let owner_user_id = live.owner_user_id;
        let mut active = lock(&self.active);
        if !active
            .get(&owner_user_id)
            .is_some_and(|current| Arc::ptr_eq(current, live))
        {
            return false;
        }
        active.remove(&owner_user_id);
        drop(active);
        for kind in ["keepalive", "blocked"] {
            self.tasks.cancel(&task_name(kind, owner_user_id));
        }
        live.close_waiters();
        true
    }

    async fn handle_disconnect(self: &Arc<Self>, live: &Arc<LiveSession>, revoked: bool) {
        let owner_user_id = live.owner_user_id;
        if !self.detach(live) {
            return;
        }
        if revoked {
            self.invalidate_stored_session(owner_user_id).await;
            return;
        }
        if self.wants_session(owner_user_id).await {
            self.schedule_restart(owner_user_id);
        }
    }

    async fn wants_session(&self, owner_user_id: i64) -> bool {
        if self.keeps_online(owner_user_id) {
            return true;
        }
        self.session_needed(owner_user_id)
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(
                    "Could not check whether {owner_user_id} still needs the account: {error}"
                );
                false
            })
    }

    pub fn schedule_restart(self: &Arc<Self>, owner_user_id: i64) {
        let service = Arc::clone(self);
        self.tasks
            .ensure(&task_name("restart", owner_user_id), async move {
                service.restart_later(owner_user_id).await;
                Ok(())
            });
    }

    async fn restart_later(self: &Arc<Self>, owner_user_id: i64) {
        let mut delay = RESTART_DELAY;
        while self.wants_session(owner_user_id).await {
            tokio::time::sleep(delay).await;
            let started = {
                let _owner = self.owner_locks.hold(owner_user_id).await;
                self.start_locked(owner_user_id).await
            };
            match started {
                Ok(_) => return,
                Err(error) if is_retryable(&error) => {
                    tracing::warn!(
                        "Could not restart the account session for {owner_user_id}, retrying in {delay:?}: {error}"
                    );
                }
                Err(error) => {
                    tracing::warn!(
                        "Account session for {owner_user_id} cannot be restarted: {error}"
                    );
                    return;
                }
            }
            delay = (delay * 2).min(RESTART_MAX_DELAY);
        }
    }

    pub async fn restore(self: &Arc<Self>) -> Result<()> {
        for owner_user_id in self.db.accounts.onliner_owner_ids().await? {
            lock(&self.keep_online).insert(owner_user_id);
            if let Err(error) = self.ensure_running(owner_user_id).await {
                tracing::warn!("Failed to restore onliner for {owner_user_id}: {error}");
                if is_retryable(&error) {
                    self.schedule_restart(owner_user_id);
                }
            }
            tokio::time::sleep(RESTORE_STAGGER).await;
        }
        let mut started = 0_usize;
        for owner_user_id in usage::shared_owners(&self.db).await? {
            if !self.is_running(owner_user_id) && self.acquire(owner_user_id).await.is_some() {
                started += 1;
            }
        }
        if started > 0 {
            tracing::info!(
                "Shared account session started for {started} owner(s) without Онлайнер"
            );
        }
        Ok(())
    }

    pub async fn forget_user(&self, owner: i64) {
        self.cancel_login(owner).await;
        let _owner = self.owner_locks.hold(owner).await;
        lock(&self.keep_online).remove(&owner);
        self.stop_locked(owner);
    }

    pub fn stop_all(&self) {
        let owners: Vec<i64> = lock(&self.active).keys().copied().collect();
        for owner_user_id in owners {
            self.stop_locked(owner_user_id);
        }
        self.logins.cancel_all();
    }
}
