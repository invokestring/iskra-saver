use grammers_client::InvocationError;

const SESSION_ERRORS: [&str; 6] = [
    "AUTH_KEY_UNREGISTERED",
    "SESSION_REVOKED",
    "USER_DEACTIVATED",
    "USER_DEACTIVATED_BAN",
    "AUTH_KEY_DUPLICATED",
    "SESSION_EXPIRED",
];
const UNAUTHORIZED: i32 = 401;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AccountError {
    #[error("account API credentials are not configured")]
    NotConfigured,
    #[error("invalid phone number")]
    InvalidPhone,
    #[error("authorization code request timed out")]
    CodeRequestTimeout,
    #[error("authorization code request failed")]
    CodeRequestFailed,
    #[error("authorization is rate limited")]
    FloodWait,
    #[error("authorization session is missing")]
    SessionMissing,
    #[error("authorization code check timed out")]
    CodeCheckTimeout,
    #[error("authorization code is invalid")]
    CodeRejected,
    #[error("authorization code expired")]
    CodeExpired,
    #[error("authorization password check timed out")]
    PasswordCheckTimeout,
    #[error("authorization password is invalid")]
    PasswordRejected,
    #[error("could not read authorized account")]
    AccountReadFailed,
    #[error("account session start timed out")]
    StartTimeout,
    #[error("could not start account session")]
    ClientStart,
    #[error("stored session is not authorized")]
    SessionInvalid,
    #[error("account session is not running")]
    NotRunning,
    #[error("{0}")]
    Request(String),
}

impl AccountError {
    pub fn is_retryable_start(&self) -> bool {
        matches!(self, Self::ClientStart | Self::StartTimeout)
    }
}

pub fn is_session_revoked(error: &InvocationError) -> bool {
    match error {
        InvocationError::Rpc(rpc) => {
            rpc.code == UNAUTHORIZED || SESSION_ERRORS.iter().any(|name| rpc.is(name))
        }
        _ => false,
    }
}

pub fn code_request_failure(error: &InvocationError) -> AccountError {
    if error.is("PHONE_NUMBER_INVALID") {
        AccountError::InvalidPhone
    } else if error.is("FLOOD_WAIT") || error.is("PHONE_NUMBER_FLOOD") {
        AccountError::FloodWait
    } else {
        AccountError::CodeRequestFailed
    }
}
