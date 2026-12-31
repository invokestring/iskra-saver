use std::sync::{Arc, LazyLock};

use regex::Regex;

use crate::db::Database;
use crate::services::access::{AccessControl, is_admin};
use crate::util::time::{Timestamp, days};

pub const MAX_BAN_DAYS: u64 = 3_650;
const MAX_DAY_DIGITS: usize = 6;
const FOREVER_WORDS: [&str; 2] = ["навсегда", "forever"];
const DAY_SUFFIXES: [&str; 3] = ["день", "дня", "дней"];

static NUMERIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[0-9]{1,18}$").expect("valid numeric pattern"));
static USERNAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[A-Za-z][A-Za-z0-9_]{3,31}$").expect("valid username pattern"));

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InvalidBanTarget {
    #[error("ban target is blank")]
    Blank,
    #[error("numeric ban target is out of range")]
    NumberOutOfRange,
    #[error("ban target is not a valid username")]
    BadUsername,
    #[error("admins cannot be banned")]
    Admin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("ban duration was not recognised")]
pub struct InvalidBanDuration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BanLength {
    Forever,
    Days(u64),
}

impl BanLength {
    pub fn expires_at(self, now: Timestamp) -> Option<Timestamp> {
        match self {
            Self::Forever => None,
            Self::Days(count) => Some(now.plus(days(count))),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BanError {
    #[error(transparent)]
    Target(#[from] InvalidBanTarget),
    #[error(transparent)]
    Storage(#[from] crate::error::Error),
}

struct BanTarget {
    user_id: Option<i64>,
    username: Option<String>,
}

fn days_from_digits(digits: &str) -> Result<BanLength, InvalidBanDuration> {
    if digits.len() > MAX_DAY_DIGITS {
        return Err(InvalidBanDuration);
    }
    let count: u64 = digits.parse().map_err(|_| InvalidBanDuration)?;
    if (1..=MAX_BAN_DAYS).contains(&count) {
        Ok(BanLength::Days(count))
    } else {
        Err(InvalidBanDuration)
    }
}

pub fn parse_ban_length(value: &str) -> Result<BanLength, InvalidBanDuration> {
    let lowered = value.trim().to_lowercase();
    if FOREVER_WORDS.contains(&lowered.as_str()) {
        return Ok(BanLength::Forever);
    }
    let digits: String = lowered.chars().filter(char::is_ascii_digit).collect();
    if DAY_SUFFIXES.iter().any(|suffix| lowered.ends_with(suffix)) && !digits.is_empty() {
        return days_from_digits(&digits);
    }
    if !lowered.is_empty() && lowered.chars().all(|character| character.is_ascii_digit()) {
        return days_from_digits(&lowered);
    }
    Err(InvalidBanDuration)
}

fn require_not_admin(user_id: i64) -> Result<(), InvalidBanTarget> {
    if is_admin(user_id) {
        Err(InvalidBanTarget::Admin)
    } else {
        Ok(())
    }
}

pub struct BanService {
    pub db: Arc<Database>,
    pub access: Arc<AccessControl>,
}

impl BanService {
    async fn resolve_target(&self, raw_target: &str) -> Result<BanTarget, BanError> {
        let value = raw_target.trim();
        if value.is_empty() {
            return Err(InvalidBanTarget::Blank.into());
        }
        let numeric = value.chars().all(|character| character.is_ascii_digit())
            || (value.starts_with('-') && value.len() > 1);
        if numeric {
            self.numeric_target(value).await
        } else {
            self.username_target(value).await
        }
    }

    async fn numeric_target(&self, value: &str) -> Result<BanTarget, BanError> {
        let user_id: i64 = NUMERIC
            .is_match(value)
            .then(|| value.parse().ok())
            .flatten()
            .ok_or(InvalidBanTarget::NumberOutOfRange)?;
        require_not_admin(user_id)?;
        let username = self
            .db
            .users
            .get(user_id)
            .await?
            .and_then(|profile| profile.username);
        Ok(BanTarget {
            user_id: Some(user_id),
            username,
        })
    }

    async fn username_target(&self, value: &str) -> Result<BanTarget, BanError> {
        let stripped = value.strip_prefix('@').unwrap_or(value);
        if !USERNAME.is_match(stripped) {
            return Err(InvalidBanTarget::BadUsername.into());
        }
        let username = stripped.to_lowercase();
        let Some(profile) = self.db.users.find(&username).await? else {
            return Ok(BanTarget {
                user_id: None,
                username: Some(username),
            });
        };
        require_not_admin(profile.user_id)?;
        Ok(BanTarget {
            user_id: Some(profile.user_id),
            username: profile.username,
        })
    }

    pub async fn ban(
        &self,
        raw_target: &str,
        reason: Option<&str>,
        length: BanLength,
    ) -> Result<(), BanError> {
        let target = self.resolve_target(raw_target).await?;
        let expires_at = length.expires_at(Timestamp::now());
        self.db
            .bans
            .create(
                target.user_id,
                target.username.as_deref(),
                reason,
                expires_at,
            )
            .await?;
        self.access.forget_ban_misses();
        Ok(())
    }

    pub async fn unban(&self, raw_target: &str) -> Result<bool, BanError> {
        let target = self.resolve_target(raw_target).await?;
        let (user_id, username) = (target.user_id, target.username.as_deref());
        let lifted = self.db.bans.lift(user_id, username).await?;
        self.access.forget_ban_misses();
        Ok(lifted > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ban_lengths() {
        assert_eq!(parse_ban_length("Навсегда"), Ok(BanLength::Forever));
        assert_eq!(parse_ban_length(" 7 дней "), Ok(BanLength::Days(7)));
        assert_eq!(parse_ban_length("30"), Ok(BanLength::Days(30)));
        assert_eq!(parse_ban_length("0"), Err(InvalidBanDuration));
        assert_eq!(parse_ban_length("3651"), Err(InvalidBanDuration));
        assert_eq!(parse_ban_length("неделя"), Err(InvalidBanDuration));
    }
}
