use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use grammers_client::SignInError;
use grammers_client::client::{LoginToken, PasswordToken};
use regex::Regex;

use super::connection::{Connection, credentials};
use super::errors::{AccountError, code_request_failure};
use super::identity::account_label;
use super::session::StoredSession;
use crate::util::limits::KeyedLocks;
use crate::util::phone;

const PENDING_TIMEOUT: Duration = Duration::from_secs(600);
pub const STEP_TIMEOUT: Duration = Duration::from_secs(90);

static PHONE_ALLOWED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\+?[0-9]{5,20}$").expect("valid phone pattern"));

pub fn normalize_phone_number(value: &str) -> Result<String, AccountError> {
    let normalized = value.trim().replace('＋', "+");
    let digits: String = normalized.chars().filter(char::is_ascii_digit).collect();
    let phone = format!(
        "{}{digits}",
        if normalized.starts_with('+') { "+" } else { "" }
    );
    if PHONE_ALLOWED.is_match(&phone) {
        Ok(phone)
    } else {
        Err(AccountError::InvalidPhone)
    }
}

async fn within<T, E>(
    step: impl Future<Output = Result<T, E>>,
    timeout: AccountError,
) -> Result<Result<T, E>, AccountError> {
    tokio::time::timeout(STEP_TIMEOUT, step)
        .await
        .map_err(|_| timeout)
}

pub struct AuthorizedAccount {
    pub session: Vec<u8>,
    pub masked_phone: Option<String>,
    pub account_user_id: i64,
    pub label: String,
}

pub enum CodeOutcome {
    PasswordRequired,
    Authorized(AuthorizedAccount),
}

enum Stage {
    AwaitingCode(LoginToken),
    AwaitingPassword(PasswordToken),
}

struct PendingLogin {
    generation: u64,
    connection: Connection,
    masked_phone: Option<String>,
}

type PendingMap = Arc<Mutex<HashMap<i64, (PendingLogin, Stage)>>>;

#[derive(Default)]
pub struct Logins {
    pending: PendingMap,
    locks: KeyedLocks<i64>,
    generations: AtomicU64,
}

fn lock(pending: &PendingMap) -> MutexGuard<'_, HashMap<i64, (PendingLogin, Stage)>> {
    pending.lock().unwrap_or_else(PoisonError::into_inner)
}

impl PendingLogin {
    async fn authorized(&self) -> Result<AuthorizedAccount, AccountError> {
        let me = within(
            self.connection.client.get_me(),
            AccountError::AccountReadFailed,
        )
        .await?
        .map_err(|_| AccountError::AccountReadFailed)?;
        let session = self
            .connection
            .session
            .encode()
            .map_err(|_| AccountError::AccountReadFailed)?;
        Ok(AuthorizedAccount {
            session,
            masked_phone: self.masked_phone.clone(),
            account_user_id: me.id().bare_id_unchecked(),
            label: account_label(&me),
        })
    }
}

impl Logins {
    fn take(&self, owner_user_id: i64) -> Result<(PendingLogin, Stage), AccountError> {
        lock(&self.pending)
            .remove(&owner_user_id)
            .ok_or(AccountError::SessionMissing)
    }

    fn put_back(&self, owner_user_id: i64, login: PendingLogin, stage: Stage) {
        lock(&self.pending).insert(owner_user_id, (login, stage));
    }

    pub async fn cancel(&self, owner_user_id: i64) {
        let _owner = self.locks.hold(owner_user_id).await;
        lock(&self.pending).remove(&owner_user_id);
    }

    pub fn cancel_all(&self) {
        lock(&self.pending).clear();
    }

    pub async fn begin(&self, owner_user_id: i64, phone_number: &str) -> Result<(), AccountError> {
        let _owner = self.locks.hold(owner_user_id).await;
        let phone = normalize_phone_number(phone_number)?;
        lock(&self.pending).remove(&owner_user_id);
        let credentials = credentials()?;
        let (connection, _updates) =
            Connection::open(Arc::new(StoredSession::fresh()), credentials);
        let token = within(
            connection
                .client
                .request_login_code(&phone, credentials.api_hash),
            AccountError::CodeRequestTimeout,
        )
        .await?
        .map_err(|error| code_request_failure(&error))?;
        let generation = self.generations.fetch_add(1, Ordering::Relaxed);
        let login = PendingLogin {
            generation,
            connection,
            masked_phone: phone::mask(&phone),
        };
        self.put_back(owner_user_id, login, Stage::AwaitingCode(token));
        self.expire_later(owner_user_id, generation);
        Ok(())
    }

    fn expire_later(&self, owner_user_id: i64, generation: u64) {
        let pending = Arc::clone(&self.pending);
        tokio::spawn(async move {
            tokio::time::sleep(PENDING_TIMEOUT).await;
            let mut map = lock(&pending);
            if map
                .get(&owner_user_id)
                .is_some_and(|(login, _)| login.generation == generation)
            {
                map.remove(&owner_user_id);
            }
        });
    }

    pub async fn complete_code(
        &self,
        owner_user_id: i64,
        code: &str,
    ) -> Result<CodeOutcome, AccountError> {
        let _owner = self.locks.hold(owner_user_id).await;
        let (login, stage) = self.take(owner_user_id)?;
        let Stage::AwaitingCode(token) = stage else {
            self.put_back(owner_user_id, login, stage);
            return Err(AccountError::SessionMissing);
        };
        let normalized: String = code
            .chars()
            .filter(|character| !matches!(character, ' ' | '-'))
            .collect();
        let signed = within(
            login.connection.client.sign_in(&token, normalized.trim()),
            AccountError::CodeCheckTimeout,
        )
        .await;
        match signed {
            Err(timeout) => {
                self.put_back(owner_user_id, login, Stage::AwaitingCode(token));
                Err(timeout)
            }
            Ok(Ok(_)) => Ok(CodeOutcome::Authorized(login.authorized().await?)),
            Ok(Err(SignInError::PasswordRequired(password))) => {
                self.put_back(owner_user_id, login, Stage::AwaitingPassword(password));
                Ok(CodeOutcome::PasswordRequired)
            }
            Ok(Err(SignInError::Other(error))) if error.is("PHONE_CODE_EXPIRED") => {
                Err(AccountError::CodeExpired)
            }
            Ok(Err(_)) => {
                self.put_back(owner_user_id, login, Stage::AwaitingCode(token));
                Err(AccountError::CodeRejected)
            }
        }
    }

    pub async fn complete_password(
        &self,
        owner_user_id: i64,
        password: &str,
    ) -> Result<AuthorizedAccount, AccountError> {
        let _owner = self.locks.hold(owner_user_id).await;
        if password.is_empty() {
            return Err(AccountError::PasswordRejected);
        }
        let (login, stage) = self.take(owner_user_id)?;
        let Stage::AwaitingPassword(token) = stage else {
            self.put_back(owner_user_id, login, stage);
            return Err(AccountError::SessionMissing);
        };
        let checked = within(
            login.connection.client.check_password(token, password),
            AccountError::PasswordCheckTimeout,
        )
        .await;
        match checked {
            Ok(Ok(_)) => login.authorized().await,
            Ok(Err(SignInError::InvalidPassword(retry))) => {
                self.put_back(owner_user_id, login, Stage::AwaitingPassword(retry));
                Err(AccountError::PasswordRejected)
            }
            Ok(Err(_)) => Err(AccountError::PasswordRejected),
            Err(timeout) => Err(timeout),
        }
    }
}
