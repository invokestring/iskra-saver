use std::time::Duration;

use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Timestamp(u64);

impl Timestamp {
    pub fn now() -> Self {
        Self::from_datetime(Utc::now())
    }

    pub fn from_unix(seconds: i64) -> Self {
        Self(u64::try_from(seconds).unwrap_or(0))
    }

    pub fn from_datetime(moment: DateTime<Utc>) -> Self {
        Self::from_unix(moment.timestamp())
    }

    pub const fn unix(self) -> u64 {
        self.0
    }

    pub fn unix_signed(self) -> i64 {
        i64::try_from(self.0).unwrap_or(i64::MAX)
    }

    pub fn to_utc(self) -> DateTime<Utc> {
        Utc.timestamp_opt(self.unix_signed(), 0)
            .single()
            .unwrap_or_default()
    }

    pub fn plus(self, duration: Duration) -> Self {
        Self(self.0.saturating_add(duration.as_secs()))
    }

    pub fn minus(self, duration: Duration) -> Self {
        Self(self.0.saturating_sub(duration.as_secs()))
    }

    pub fn elapsed_since(self, earlier: Self) -> Duration {
        Duration::from_secs(self.0.saturating_sub(earlier.0))
    }

    pub fn is_within(self, window: Duration, now: Self) -> bool {
        now.elapsed_since(self) < window
    }
}

pub const fn minutes(count: u64) -> Duration {
    Duration::from_secs(count * 60)
}

pub const fn hours(count: u64) -> Duration {
    Duration::from_secs(count * 3_600)
}

pub const fn days(count: u64) -> Duration {
    Duration::from_secs(count * 86_400)
}
