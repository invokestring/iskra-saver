use serde::Serialize;
use tarant::{Client, Iter, Space, Update};

use crate::error::Result;
use crate::models::cards::CardTarget;
use crate::util::time::Timestamp;

#[derive(Serialize)]
struct NewCardTarget<'a> {
    id: Option<u64>,
    owner_user_id: i64,
    chat_ref: &'a str,
    title: Option<&'a str>,
    command: &'a str,
    interval_seconds: u64,
    enabled: bool,
    next_attempt_at: Option<Timestamp>,
    last_attempt_at: Option<Timestamp>,
    last_result: Option<&'a str>,
}

pub struct NewCard<'a> {
    pub chat_ref: &'a str,
    pub title: Option<&'a str>,
    pub command: &'a str,
    pub interval_seconds: u64,
}

pub struct CardSchedule<'a> {
    pub next_attempt_at: Option<Timestamp>,
    pub last_attempt_at: Option<Timestamp>,
    pub last_result: Option<&'a str>,
    pub title: Option<&'a str>,
}

pub struct CardRepository {
    client: Client,
    space: Space<CardTarget>,
}

impl CardRepository {
    pub(super) fn new(client: &Client) -> Self {
        Self {
            client: client.clone(),
            space: client.space("card_targets"),
        }
    }

    pub async fn create(
        &self,
        owner_user_id: i64,
        card: NewCard<'_>,
    ) -> Result<Option<CardTarget>> {
        let target = NewCardTarget {
            id: None,
            owner_user_id,
            chat_ref: card.chat_ref,
            title: card.title,
            command: card.command,
            interval_seconds: card.interval_seconds,
            enabled: true,
            next_attempt_at: None,
            last_attempt_at: None,
            last_result: None,
        };
        self.client
            .space::<NewCardTarget<'_>>("card_targets")
            .insert(&target)
            .await?;
        self.newest_of(owner_user_id).await
    }

    async fn newest_of(&self, owner_user_id: i64) -> Result<Option<CardTarget>> {
        Ok(self
            .space
            .index("owner")
            .select(owner_user_id)
            .iterator(Iter::Req)
            .limit(1)
            .await?
            .into_iter()
            .next())
    }

    pub async fn enabled_count_of(&self, owner_user_id: i64) -> Result<usize> {
        Ok(self
            .of_owner(owner_user_id)
            .await?
            .iter()
            .filter(|target| target.enabled)
            .count())
    }

    pub async fn of_owner(&self, owner_user_id: i64) -> Result<Vec<CardTarget>> {
        Ok(self.space.index("owner").select(owner_user_id).await?)
    }

    pub async fn get(&self, owner_user_id: i64, target_id: u64) -> Result<Option<CardTarget>> {
        Ok(self
            .space
            .index("owner")
            .select((owner_user_id, target_id))
            .limit(1)
            .await?
            .into_iter()
            .next())
    }

    pub async fn enabled(&self) -> Result<Vec<CardTarget>> {
        let mut targets: Vec<CardTarget> = self
            .space
            .select(())
            .iterator(Iter::All)
            .await?
            .into_iter()
            .filter(|target| target.enabled)
            .collect();
        targets.sort_by_key(|target| (target.owner_user_id, target.id));
        Ok(targets)
    }

    pub async fn set_enabled(
        &self,
        owner_user_id: i64,
        target_id: u64,
        enabled: bool,
    ) -> Result<()> {
        if self.get(owner_user_id, target_id).await?.is_some() {
            let none: Option<Timestamp> = None;
            self.space
                .update(
                    target_id,
                    Update::new()
                        .set("enabled", enabled)
                        .set("next_attempt_at", none),
                )
                .await?;
        }
        Ok(())
    }

    pub async fn delete(&self, owner_user_id: i64, target_id: u64) -> Result<()> {
        if self.get(owner_user_id, target_id).await?.is_some() {
            self.space.delete(target_id).await?;
        }
        Ok(())
    }

    pub async fn update_schedule(
        &self,
        target_id: u64,
        schedule: CardSchedule<'_>,
    ) -> Result<bool> {
        let mut ops = Update::new()
            .set("next_attempt_at", schedule.next_attempt_at)
            .set("last_attempt_at", schedule.last_attempt_at)
            .set("last_result", schedule.last_result);
        if let Some(title) = schedule.title {
            ops = ops.set("title", title);
        }
        Ok(self.space.update(target_id, ops).await?.is_some())
    }
}
