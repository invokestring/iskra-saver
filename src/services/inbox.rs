use std::sync::Arc;

use paperplane::types::{BusinessMessagesDeleted, Message};

use crate::error::Result;
use crate::services::auto_responder::AutoResponder;
use crate::services::business::DeliveryPolicy;
use crate::services::commands::BusinessCommands;
use crate::services::logger::BusinessLogger;
use crate::services::sticker_cleaner::StickerCleaner;
use crate::state::snapshot::MessageSnapshot;

pub struct BusinessInbox {
    pub logger: Arc<BusinessLogger>,
    pub commands: Arc<BusinessCommands>,
    pub cleaner: Arc<StickerCleaner>,
    pub responder: Arc<AutoResponder>,
    pub policy: Arc<DeliveryPolicy>,
}

fn is_gift(message: &Message) -> bool {
    message.gift.is_some() || message.unique_gift.is_some() || message.gift_upgrade_sent.is_some()
}

impl BusinessInbox {
    pub async fn handle_new(&self, message: &Message) -> Result<()> {
        if is_gift(message) {
            return Ok(());
        }
        let Some(snapshot) = self.logger.record_new(message).await? else {
            return Ok(());
        };
        self.note_owner_activity(message, &snapshot).await?;
        if self.commands.handle(message).await? || self.intercepted(message, &snapshot).await? {
            return Ok(());
        }
        self.maybe_auto_reply(message, &snapshot).await
    }

    pub async fn handle_edited(&self, message: &Message) -> Result<()> {
        if is_gift(message) {
            return Ok(());
        }
        self.logger.handle_edited(message).await
    }

    pub async fn handle_deleted(&self, deleted: &BusinessMessagesDeleted) -> Result<()> {
        self.logger.handle_deleted(deleted).await
    }

    async fn note_owner_activity(
        &self,
        message: &Message,
        snapshot: &MessageSnapshot,
    ) -> Result<()> {
        match snapshot.owner_user_id {
            Some(owner) if snapshot.is_owner_message && message.sender_business_bot.is_none() => {
                let connection_id = &snapshot.business_connection_id;
                self.responder
                    .note_owner_activity(owner, connection_id, snapshot.chat_id, snapshot.date)
                    .await
            }
            _ => Ok(()),
        }
    }

    async fn intercepted(&self, message: &Message, snapshot: &MessageSnapshot) -> Result<bool> {
        let connection_id = &snapshot.business_connection_id;
        if !snapshot.is_owner_message
            && self
                .commands
                .is_chat_muted(connection_id, snapshot.chat_id)
                .await?
            && self.policy.should_deliver_outgoing(connection_id).await?
            && self.commands.delete_muted_message(message).await?
        {
            return Ok(true);
        }
        self.cleaner
            .maybe_delete(message, snapshot.owner_user_id, snapshot.is_owner_message)
            .await
    }

    async fn maybe_auto_reply(&self, message: &Message, snapshot: &MessageSnapshot) -> Result<()> {
        let Some(owner) = snapshot
            .owner_user_id
            .filter(|_| !snapshot.is_owner_message)
        else {
            return Ok(());
        };
        if self.responder.is_known_inactive(owner)
            || !self
                .policy
                .should_deliver_outgoing(&snapshot.business_connection_id)
                .await?
        {
            return Ok(());
        }
        self.responder
            .maybe_send(owner, message, snapshot.date)
            .await
    }
}
