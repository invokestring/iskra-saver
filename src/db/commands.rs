use serde::Serialize;
use tarant::{Client, Iter, Space, Update};

use crate::error::Result;
use crate::models::user::CommandStat;
use crate::util::time::Timestamp;

#[derive(Serialize, serde::Deserialize)]
struct Invocation {
    id: Option<u64>,
    user_id: i64,
    command: String,
    used_at: Timestamp,
}

pub struct CommandRepository {
    usage: Space<CommandStat>,
    invocations: Space<Invocation>,
}

impl CommandRepository {
    pub(super) fn new(client: &Client) -> Self {
        Self {
            usage: client.space("command_usage"),
            invocations: client.space("command_invocations"),
        }
    }

    pub async fn record_usage(&self, user_id: i64, command: &str) -> Result<()> {
        let now = Timestamp::now();
        let fresh = CommandStat {
            user_id,
            command: command.to_owned(),
            usage_count: 1,
            first_used_at: now,
            last_used_at: now,
        };
        self.usage
            .upsert(
                &fresh,
                Update::new().add("usage_count", 1).set("last_used_at", now),
            )
            .await?;
        Ok(())
    }

    pub async fn stats(&self, user_id: i64) -> Result<Vec<CommandStat>> {
        let mut stats = self.usage.select(user_id).await?;
        stats.sort_by(|left, right| {
            right
                .usage_count
                .cmp(&left.usage_count)
                .then(left.command.cmp(&right.command))
        });
        Ok(stats)
    }

    pub async fn count_recent_invocations(
        &self,
        user_id: i64,
        command: &str,
        since: Timestamp,
    ) -> Result<usize> {
        let recent = self
            .invocations
            .index("lookup")
            .select((user_id, command, since))
            .iterator(Iter::Ge)
            .await?;
        Ok(recent
            .iter()
            .take_while(|entry| entry.user_id == user_id && entry.command == command)
            .count())
    }

    pub async fn add_invocation(
        &self,
        user_id: i64,
        command: &str,
        used_at: Timestamp,
    ) -> Result<()> {
        let created = Invocation {
            id: None,
            user_id,
            command: command.to_owned(),
            used_at,
        };
        self.invocations.insert(&created).await?;
        Ok(())
    }

    pub async fn delete_invocation(
        &self,
        user_id: i64,
        command: &str,
        used_at: Timestamp,
    ) -> Result<()> {
        let stored = self
            .invocations
            .index("lookup")
            .select((user_id, command, used_at))
            .limit(1)
            .await?;
        if let Some(id) = stored.first().and_then(|entry| entry.id) {
            self.invocations.delete(id).await?;
        }
        Ok(())
    }
}
