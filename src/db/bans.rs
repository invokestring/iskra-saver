use serde::Serialize;
use tarant::Client;

use crate::error::Result;
use crate::models::ban::BanRecord;
use crate::util::time::Timestamp;

#[derive(Serialize)]
struct NewBan<'a> {
    id: Option<u64>,
    user_id: Option<i64>,
    username: Option<&'a str>,
    reason: Option<&'a str>,
    expires_at: Option<Timestamp>,
    active: bool,
    created_at: Timestamp,
}

pub struct BanRepository {
    client: Client,
}

impl BanRepository {
    pub(super) fn new(client: &Client) -> Self {
        Self {
            client: client.clone(),
        }
    }

    pub async fn create(
        &self,
        user_id: Option<i64>,
        username: Option<&str>,
        reason: Option<&str>,
        expires_at: Option<Timestamp>,
    ) -> Result<()> {
        let username = username.map(str::to_lowercase);
        let ban = NewBan {
            id: None,
            user_id,
            username: username.as_deref(),
            reason,
            expires_at,
            active: true,
            created_at: Timestamp::now(),
        };
        self.client.space::<NewBan<'_>>("bans").insert(&ban).await?;
        Ok(())
    }

    pub async fn resolve_active(
        &self,
        user_id: Option<i64>,
        username: Option<&str>,
    ) -> Result<Option<BanRecord>> {
        let username = username.map(str::to_lowercase);
        let (ban,): (Option<BanRecord>,) = self
            .client
            .call("iskra_resolve_ban", (user_id, username, Timestamp::now()))
            .await?;
        Ok(ban)
    }

    pub async fn lift(&self, user_id: Option<i64>, username: Option<&str>) -> Result<u64> {
        let username = username.map(str::to_lowercase);
        let (lifted,): (u64,) = self
            .client
            .call("iskra_lift_bans", (user_id, username, Timestamp::now()))
            .await?;
        Ok(lifted)
    }
}
