use std::sync::Arc;

use crate::db::Database;
use crate::error::Result;
use crate::services::access::{AccessControl, is_admin};
use crate::services::flags::BotFlags;
use crate::services::subscription::SubscriptionGate;
use crate::state::connections::ConnectionRegistry;

pub struct DeliveryPolicy {
    db: Arc<Database>,
    flags: Arc<BotFlags>,
    access: Arc<AccessControl>,
    subscription: Arc<SubscriptionGate>,
    connections: Arc<ConnectionRegistry>,
}

impl DeliveryPolicy {
    pub fn new(
        db: Arc<Database>,
        flags: Arc<BotFlags>,
        access: Arc<AccessControl>,
        subscription: Arc<SubscriptionGate>,
        connections: Arc<ConnectionRegistry>,
    ) -> Self {
        Self {
            db,
            flags,
            access,
            subscription,
            connections,
        }
    }

    pub async fn owner_may_receive(&self, owner_user_id: i64) -> Result<bool> {
        if is_admin(owner_user_id) {
            return Ok(true);
        }
        if !self.flags.is_bot_enabled().await?
            || self
                .access
                .active_ban_of_known_user(owner_user_id)
                .await?
                .is_some()
        {
            return Ok(false);
        }
        Ok(self.subscription.state(owner_user_id).await? == Some(true))
    }

    pub async fn should_deliver_outgoing(&self, connection_id: &str) -> Result<bool> {
        match self.connections.owner_of(connection_id) {
            Some(owner) => self.owner_may_receive(owner).await,
            None => self.flags.is_bot_enabled().await,
        }
    }

    pub async fn should_deliver_actor_log(
        &self,
        connection_id: &str,
        actor_user_id: Option<i64>,
        actor_username: Option<&str>,
    ) -> Result<bool> {
        if !self.should_deliver_outgoing(connection_id).await? {
            return Ok(false);
        }
        let Some(actor) = actor_user_id else {
            return Ok(true);
        };
        let owner = self.connections.owner_of(connection_id);
        if owner == Some(actor) {
            return Ok(false);
        }
        if self
            .access
            .active_ban(Some(actor), actor_username)
            .await?
            .is_some()
        {
            return Ok(false);
        }
        match owner {
            Some(owner) => Ok(!self
                .db
                .owner_blocks
                .is_blocked_by_owner(owner, actor)
                .await?),
            None => Ok(true),
        }
    }
}
