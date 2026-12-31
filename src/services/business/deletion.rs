use std::sync::Arc;
use std::time::Duration;

use paperplane::Bot;

use crate::error::Result;
use crate::runtime::tasks::TaskSupervisor;
use crate::state::connections::{ConnectionRegistry, Right};
use crate::state::message_store::MessageStore;
use crate::state::snapshot::MessageKey;
use crate::util::text::log_tail;

pub struct BusinessDeletion {
    bot: Bot,
    connections: Arc<ConnectionRegistry>,
    messages: Arc<MessageStore>,
    tasks: Arc<TaskSupervisor>,
}

impl BusinessDeletion {
    pub fn new(
        bot: Bot,
        connections: Arc<ConnectionRegistry>,
        messages: Arc<MessageStore>,
        tasks: Arc<TaskSupervisor>,
    ) -> Self {
        Self {
            bot,
            connections,
            messages,
            tasks,
        }
    }

    pub async fn delete(&self, connection_id: &str, chat_id: i64, message_id: i64) -> Result<bool> {
        if !self
            .connections
            .has_right(connection_id, Right::DeleteAllMessages)
        {
            return Ok(false);
        }
        let key = MessageKey::new(connection_id, chat_id, message_id);
        self.messages.suppress_delete_notification(key.clone());
        match self
            .bot
            .delete_business_messages(connection_id, [message_id])
            .await
        {
            Ok(true) => Ok(true),
            Ok(false) => {
                self.messages.forget_suppressed(&key);
                Ok(false)
            }
            Err(error) => {
                self.messages.forget_suppressed(&key);
                tracing::warn!(
                    "Failed to delete business message in {}: {error}",
                    log_tail(Some(connection_id))
                );
                Ok(false)
            }
        }
    }

    pub fn delete_later(
        self: &Arc<Self>,
        connection_id: &str,
        chat_id: i64,
        message_id: i64,
        delay: Duration,
    ) {
        let deletion = Arc::clone(self);
        let connection_id = connection_id.to_owned();
        self.tasks.spawn("delayed-business-delete", async move {
            tokio::time::sleep(delay).await;
            deletion
                .delete(&connection_id, chat_id, message_id)
                .await
                .map(drop)
        });
    }
}
