use std::collections::HashSet;

use serde::Serialize;
use tarant::{Client, Iter, Space};

use crate::config;
use crate::error::Result;
use crate::util::time::Timestamp;

#[derive(Debug, Serialize)]
pub struct RetentionCutoffs {
    command_invocations: Timestamp,
    auto_responder_chats: Timestamp,
}

impl RetentionCutoffs {
    pub fn at(now: Timestamp) -> Self {
        Self {
            command_invocations: now.minus(config::COMMAND_INVOCATION_RETENTION),
            auto_responder_chats: now.minus(config::AUTO_RESPONDER_CHAT_RETENTION),
        }
    }
}

pub struct MaintenanceRepository {
    client: Client,
    cache_day: Space<(i64,)>,
}

impl MaintenanceRepository {
    pub(super) fn new(client: &Client) -> Self {
        Self {
            client: client.clone(),
            cache_day: client.space("cache_day"),
        }
    }

    pub async fn purge(&self, cutoffs: &RetentionCutoffs) -> Result<u64> {
        let (removed,): (Vec<u64>,) = self.client.call("iskra_purge", (cutoffs,)).await?;
        Ok(removed.iter().sum())
    }

    pub async fn short_retention_owners(&self) -> Result<HashSet<i64>> {
        let owners = self.cache_day.select(()).iterator(Iter::All).await?;
        Ok(owners.into_iter().map(|(owner,)| owner).collect())
    }

    pub async fn set_short_retention(&self, owner: i64, enabled: bool) -> Result<()> {
        if enabled {
            self.cache_day.replace(&(owner,)).await?;
        } else {
            self.cache_day.delete(owner).await?;
        }
        Ok(())
    }

    pub async fn erase_owner(&self, owner: i64) -> Result<bool> {
        let (erased,) = self.client.call("iskra_erase_owner", (owner,)).await?;
        Ok(erased)
    }

    pub async fn private_users(&self) -> Result<u64> {
        let (count,) = self.client.call("iskra_private_users", ()).await?;
        Ok(count)
    }
}
