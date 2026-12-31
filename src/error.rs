use paperplane::{ApiErrorKind, Error as TelegramError};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database request failed: {0}")]
    Database(#[from] tarant::Error),
    #[error("telegram request failed: {0}")]
    Telegram(#[from] TelegramError),
    #[error("i/o failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("json encoding failed: {0}")]
    Json(#[from] serde_json::Error),
    #[error("state storage failed: {0}")]
    State(#[from] paperplane::FsmError),
    #[error("image processing failed: {0}")]
    Image(#[from] image::ImageError),
    #[error("account session failed: {0}")]
    Account(#[from] crate::mtproto::AccountError),
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    pub fn invalid(reason: impl Into<String>) -> Self {
        Self::Invalid(reason.into())
    }

    pub fn telegram(&self) -> Option<&TelegramError> {
        match self {
            Self::Telegram(error) => Some(error),
            _ => None,
        }
    }
}

pub trait TelegramFailure {
    fn api_description(&self) -> Option<String>;
    fn api_kind(&self) -> Option<ApiErrorKind>;

    fn mentions(&self, markers: &[&str]) -> bool {
        self.api_description().is_some_and(|description| {
            let lowered = description.to_lowercase();
            markers.iter().any(|marker| lowered.contains(marker))
        })
    }

    fn is_bot_blocked(&self) -> bool {
        matches!(
            self.api_kind(),
            Some(ApiErrorKind::BotBlocked | ApiErrorKind::UserDeactivated)
        )
    }

    fn is_entity_text_invalid(&self) -> bool {
        self.mentions(&[
            "entity_text_invalid",
            "can't parse entities",
            "unexpected end tag",
        ])
    }

    fn is_profile_button_rejected(&self) -> bool {
        self.is_bad_request()
            && self.mentions(&[
                "button_user_privacy_restricted",
                "button_user_invalid",
                "user_id_invalid",
                "button_url_invalid",
                "inline keyboard button url",
                "can't parse inline keyboard button",
            ])
    }

    fn is_business_connection_invalid(&self) -> bool {
        self.mentions(&["business_connection_invalid"])
    }

    fn is_business_peer_invalid(&self) -> bool {
        self.mentions(&["business_peer_invalid", "business_connection_invalid"])
    }

    fn is_stale_callback(&self) -> bool {
        matches!(self.api_kind(), Some(ApiErrorKind::QueryTooOld))
            || self.mentions(&["query id is invalid"])
    }

    fn is_file_reference_invalid(&self) -> bool {
        self.mentions(&[
            "wrong file identifier",
            "wrong remote file identifier",
            "file reference",
            "file_id_invalid",
        ])
    }

    fn is_message_too_long(&self) -> bool {
        self.mentions(&[
            "message is too long",
            "message_too_long",
            "caption is too long",
            "media_caption_too_long",
        ])
    }

    fn is_message_not_modified(&self) -> bool {
        matches!(self.api_kind(), Some(ApiErrorKind::MessageNotModified))
    }

    fn is_bad_request(&self) -> bool;

    fn retry_after(&self) -> Option<std::time::Duration>;
}

impl TelegramFailure for TelegramError {
    fn api_description(&self) -> Option<String> {
        self.as_api().map(|api| api.description.clone())
    }

    fn api_kind(&self) -> Option<ApiErrorKind> {
        self.as_api().map(paperplane::ApiError::kind)
    }

    fn is_bad_request(&self) -> bool {
        self.as_api().is_some_and(|api| api.code == 400)
    }

    fn retry_after(&self) -> Option<std::time::Duration> {
        self.as_api().and_then(paperplane::ApiError::retry_after)
    }
}

impl TelegramFailure for Error {
    fn api_description(&self) -> Option<String> {
        self.telegram().and_then(TelegramFailure::api_description)
    }

    fn api_kind(&self) -> Option<ApiErrorKind> {
        self.telegram().and_then(TelegramFailure::api_kind)
    }

    fn is_bad_request(&self) -> bool {
        self.telegram().is_some_and(TelegramFailure::is_bad_request)
    }

    fn retry_after(&self) -> Option<std::time::Duration> {
        self.telegram().and_then(TelegramFailure::retry_after)
    }
}
