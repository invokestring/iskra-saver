use std::sync::Arc;

use super::policy::DeliveryPolicy;
use crate::db::Database;
use crate::error::Result;
use crate::state::connections::ConnectionRegistry;
use crate::telegram::delivery::{Delivery, Outgoing, Target};

pub struct OwnerNotifier {
    db: Arc<Database>,
    delivery: Arc<Delivery>,
    connections: Arc<ConnectionRegistry>,
    policy: Arc<DeliveryPolicy>,
}

impl OwnerNotifier {
    pub fn new(
        db: Arc<Database>,
        delivery: Arc<Delivery>,
        connections: Arc<ConnectionRegistry>,
        policy: Arc<DeliveryPolicy>,
    ) -> Self {
        Self {
            db,
            delivery,
            connections,
            policy,
        }
    }

    pub async fn send_action_log(&self, owner_user_id: i64, text: &str) -> Result<()> {
        for chat_id in self.log_chats(owner_user_id).await? {
            if let Err(error) = self
                .delivery
                .send_html(&Target::chat(chat_id), text, Outgoing::without_preview())
                .await
            {
                tracing::warn!("Failed to send action log: {error}");
            }
        }
        Ok(())
    }

    async fn log_chats(&self, owner_user_id: i64) -> Result<Vec<i64>> {
        if !self.policy.owner_may_receive(owner_user_id).await? {
            return Ok(Vec::new());
        }
        let connection_ids = self.connections.saved_connection_ids(owner_user_id);
        if connection_ids.is_empty() {
            let profile = self.db.users.get(owner_user_id).await?;
            return Ok(profile
                .and_then(|profile| profile.private_chat_id)
                .into_iter()
                .collect());
        }
        let mut chats: Vec<i64> = Vec::with_capacity(connection_ids.len());
        for chat_id in connection_ids
            .iter()
            .filter_map(|connection_id| self.connections.target_chat_of(connection_id))
        {
            if !chats.contains(&chat_id) {
                chats.push(chat_id);
            }
        }
        Ok(chats)
    }
}
