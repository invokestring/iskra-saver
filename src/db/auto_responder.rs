use tarant::{Client, Space, Update};

use crate::error::Result;
use crate::models::auto_responder::{AutoResponderRecord, ResponderButton, ResponderChatState};
use crate::util::time::Timestamp;

pub struct AutoResponderRepository {
    settings: Space<AutoResponderRecord>,
    chats: Space<ResponderChatState>,
}

pub struct ResponderDraft<'a> {
    pub text: Option<&'a str>,
    pub entities_json: Option<String>,
    pub media_kind: Option<&'a str>,
    pub media_file_id: Option<&'a str>,
    pub buttons: &'a [ResponderButton],
}

#[derive(Debug, Clone, Copy)]
pub enum ChatMark {
    AutoReplySent,
    OwnerActivity,
}

impl AutoResponderRepository {
    pub(super) fn new(client: &Client) -> Self {
        Self {
            settings: client.space("auto_responder"),
            chats: client.space("auto_responder_chats"),
        }
    }

    pub async fn get(&self, owner_user_id: i64) -> Result<Option<AutoResponderRecord>> {
        Ok(self.settings.get(owner_user_id).await?)
    }

    pub async fn save(
        &self,
        owner_user_id: i64,
        draft: ResponderDraft<'_>,
    ) -> Result<AutoResponderRecord> {
        let previous = self.get(owner_user_id).await?;
        let buttons_json = if draft.buttons.is_empty() {
            None
        } else {
            Some(serde_json::to_string(draft.buttons)?)
        };
        let record = AutoResponderRecord {
            owner_user_id,
            enabled: previous.as_ref().is_some_and(|record| record.enabled),
            text: draft.text.map(str::to_owned),
            entities_json: draft.entities_json,
            media_kind: draft.media_kind.map(str::to_owned),
            media_file_id: draft.media_file_id.map(str::to_owned),
            buttons_json,
            configured_at: previous
                .and_then(|record| record.configured_at)
                .or_else(|| Some(Timestamp::now())),
        };
        self.settings.replace(&record).await?;
        Ok(record)
    }

    pub async fn set_enabled(
        &self,
        owner_user_id: i64,
        enabled: bool,
    ) -> Result<Option<AutoResponderRecord>> {
        Ok(self
            .settings
            .update(owner_user_id, Update::new().set("enabled", enabled))
            .await?)
    }

    pub async fn chat_state(
        &self,
        owner_user_id: i64,
        connection_id: &str,
        chat_id: i64,
    ) -> Result<Option<ResponderChatState>> {
        Ok(self
            .chats
            .get((owner_user_id, connection_id, chat_id))
            .await?)
    }

    pub async fn mark_chat(
        &self,
        owner_user_id: i64,
        connection_id: &str,
        chat_id: i64,
        mark: ChatMark,
        at: Timestamp,
    ) -> Result<()> {
        let (reply_at, owner_at, field) = match mark {
            ChatMark::AutoReplySent => (Some(at), None, "last_auto_reply_at"),
            ChatMark::OwnerActivity => (None, Some(at), "last_owner_message_at"),
        };
        let fresh = ResponderChatState {
            owner_user_id,
            connection_id: connection_id.to_owned(),
            chat_id,
            last_auto_reply_at: reply_at,
            last_owner_message_at: owner_at,
            updated_at: at,
        };
        self.chats
            .upsert(&fresh, Update::new().set(field, at).set("updated_at", at))
            .await?;
        Ok(())
    }
}
