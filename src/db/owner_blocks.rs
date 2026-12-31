use serde::{Deserialize, Serialize};
use tarant::{Client, Space, Update};

use crate::error::Result;
use crate::util::time::Timestamp;

#[derive(Serialize, Deserialize)]
struct BlockedPair {
    owner_user_id: i64,
    counterpart_user_id: i64,
    blocked_at: Timestamp,
}

pub struct OwnerBlockRepository {
    client: Client,
    blocked: Space<BlockedPair>,
}

impl OwnerBlockRepository {
    pub(super) fn new(client: &Client) -> Self {
        Self {
            client: client.clone(),
            blocked: client.space("owner_blocked"),
        }
    }

    pub async fn is_blocked_by_owner(
        &self,
        owner_user_id: i64,
        counterpart_user_id: i64,
    ) -> Result<bool> {
        Ok(self
            .blocked
            .get((owner_user_id, counterpart_user_id))
            .await?
            .is_some())
    }

    pub async fn mark_blocked(&self, owner_user_id: i64, counterpart_user_id: i64) -> Result<()> {
        let pair = BlockedPair {
            owner_user_id,
            counterpart_user_id,
            blocked_at: Timestamp::now(),
        };
        self.blocked.upsert(&pair, Update::new()).await?;
        Ok(())
    }

    pub async fn mark_unblocked(&self, owner_user_id: i64, counterpart_user_id: i64) -> Result<()> {
        self.blocked
            .delete((owner_user_id, counterpart_user_id))
            .await?;
        Ok(())
    }

    pub async fn replace_blocked(
        &self,
        owner_user_id: i64,
        counterpart_user_ids: &[i64],
    ) -> Result<()> {
        let (_,): (bool,) = self
            .client
            .call(
                "iskra_replace_owner_blocked",
                (owner_user_id, counterpart_user_ids, Timestamp::now()),
            )
            .await?;
        Ok(())
    }
}
