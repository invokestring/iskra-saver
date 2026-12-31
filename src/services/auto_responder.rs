use std::sync::Arc;
use std::time::Duration;

use paperplane::FormattedText;
use paperplane::types::{ChatId, InputFile, Message};

use crate::db::{ChatMark, Database, ResponderDraft};
use crate::error::{Result, TelegramFailure};
use crate::models::auto_responder::{AutoResponderRecord, ResponderButton, ResponderContent};
use crate::services::business::BusinessHub;
use crate::state::connections::ConnectionRegistry;
use crate::state::message_store::MessageStore;
use crate::state::snapshot::ChatKey;
use crate::telegram::delivery::Target;
use crate::ui::keyboards::auto_responder::reply_buttons;
use crate::util::limits::{ExpiringSet, KeyedLocks};
use crate::util::text::log_tail;
use crate::util::time::{Timestamp, hours};
use crate::util::url_rules;

const OWNER_SILENCE: Duration = hours(7 * 24);
const REPLY_COOLDOWN: Duration = hours(24);
const INACTIVE_CHAT: Duration = hours(7 * 24);
const INACTIVE_SETTINGS_TTL: Duration = Duration::from_secs(60);
const SETTINGS_CACHE_LIMIT: usize = 20_000;
const DEFAULT_COLOR: &str = "обычный";
const PHOTO_KIND: &str = "photo";
const ANIMATION_KIND: &str = "animation";

fn button_style(color: &str) -> Option<Option<&'static str>> {
    match color {
        "зелёный" | "зеленый" => Some(Some("success")),
        "синий" => Some(Some("primary")),
        "красный" | "красная" => Some(Some("danger")),
        "обычный" => Some(None),
        _ => None,
    }
}

fn parse_button(line: &str) -> Option<ResponderButton> {
    let mut parts = line.splitn(3, " - ");
    let text = parts.next()?.trim();
    let url = parts.next()?.trim();
    let color = parts.next().map_or_else(
        || DEFAULT_COLOR.to_owned(),
        |color| color.trim().to_lowercase(),
    );
    let style = button_style(&color)?;
    if text.is_empty() || url.is_empty() || !url_rules::is_supported_button_url(url) {
        return None;
    }
    Some(ResponderButton {
        text: text.to_owned(),
        url: url.to_owned(),
        style: style.map(str::to_owned),
    })
}

pub fn parse_buttons(raw: &str) -> Option<Vec<ResponderButton>> {
    raw.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(parse_button)
        .collect()
}

pub struct AutoResponder {
    db: Arc<Database>,
    business: Arc<BusinessHub>,
    connections: Arc<ConnectionRegistry>,
    messages: Arc<MessageStore>,
    bot: paperplane::Bot,
    chat_locks: KeyedLocks<(i64, String, i64)>,
    settings_locks: KeyedLocks<i64>,
    inactive: ExpiringSet<i64>,
}

impl AutoResponder {
    pub fn new(
        db: Arc<Database>,
        business: Arc<BusinessHub>,
        connections: Arc<ConnectionRegistry>,
        messages: Arc<MessageStore>,
        bot: paperplane::Bot,
    ) -> Self {
        Self {
            db,
            business,
            connections,
            messages,
            bot,
            chat_locks: KeyedLocks::new(),
            settings_locks: KeyedLocks::new(),
            inactive: ExpiringSet::new(INACTIVE_SETTINGS_TTL, SETTINGS_CACHE_LIMIT),
        }
    }

    pub async fn settings(&self, owner_user_id: i64) -> Result<Option<AutoResponderRecord>> {
        self.db.auto_responder.get(owner_user_id).await
    }

    pub async fn save(
        &self,
        owner_user_id: i64,
        content: &ResponderContent,
    ) -> Result<AutoResponderRecord> {
        let entities_json = if content.entities.is_empty() {
            None
        } else {
            Some(serde_json::to_string(&content.entities)?)
        };
        let draft = ResponderDraft {
            text: content.text.as_deref(),
            entities_json,
            media_kind: content.media_kind.as_deref(),
            media_file_id: content.media_file_id.as_deref(),
            buttons: &content.buttons,
        };
        let _guard = self.settings_locks.hold(owner_user_id).await;
        let record = self.db.auto_responder.save(owner_user_id, draft).await?;
        self.inactive.remove(&owner_user_id);
        Ok(record)
    }

    pub async fn set_enabled(
        &self,
        owner_user_id: i64,
        enabled: bool,
    ) -> Result<Option<AutoResponderRecord>> {
        let _guard = self.settings_locks.hold(owner_user_id).await;
        let record = self
            .db
            .auto_responder
            .set_enabled(owner_user_id, enabled)
            .await?;
        self.inactive.remove(&owner_user_id);
        Ok(record)
    }

    pub fn forget_user(&self, owner: i64) {
        self.inactive.remove(&owner);
    }

    pub fn is_known_inactive(&self, owner_user_id: i64) -> bool {
        self.inactive.contains(&owner_user_id)
    }

    async fn active_settings(&self, owner_user_id: i64) -> Result<Option<AutoResponderRecord>> {
        let _guard = self.settings_locks.hold(owner_user_id).await;
        if self.is_known_inactive(owner_user_id) {
            return Ok(None);
        }
        let active = self
            .settings(owner_user_id)
            .await?
            .filter(|record| record.enabled && record.is_configured());
        if active.is_none() {
            self.inactive.insert(owner_user_id);
        }
        Ok(active)
    }

    pub async fn note_owner_activity(
        &self,
        owner_user_id: i64,
        connection_id: &str,
        chat_id: i64,
        at: Timestamp,
    ) -> Result<()> {
        self.db
            .auto_responder
            .mark_chat(
                owner_user_id,
                connection_id,
                chat_id,
                ChatMark::OwnerActivity,
                at,
            )
            .await
    }

    async fn can_send(
        &self,
        owner_user_id: i64,
        connection_id: &str,
        chat_id: i64,
        happened_at: Timestamp,
    ) -> Result<bool> {
        let state = self
            .db
            .auto_responder
            .chat_state(owner_user_id, connection_id, chat_id)
            .await?;
        let owner_at = state.as_ref().and_then(|state| state.last_owner_message_at);
        let replied_at = state.as_ref().and_then(|state| state.last_auto_reply_at);
        if owner_at.is_some_and(|owner_at| happened_at.elapsed_since(owner_at) < OWNER_SILENCE) {
            return Ok(false);
        }
        if let Some(replied_at) = replied_at
            && owner_at.is_none_or(|owner_at| owner_at <= replied_at)
        {
            return Ok(happened_at.elapsed_since(replied_at) >= REPLY_COOLDOWN);
        }
        if owner_at.is_some() {
            return Ok(true);
        }
        let latest = self
            .messages
            .latest_activity_before(&ChatKey::new(connection_id, chat_id), happened_at);
        Ok(latest.is_none_or(|latest| happened_at.elapsed_since(latest) >= INACTIVE_CHAT))
    }

    pub async fn maybe_send(
        &self,
        owner_user_id: i64,
        message: &Message,
        happened_at: Timestamp,
    ) -> Result<()> {
        let connection_id = message
            .business_connection_id
            .as_deref()
            .unwrap_or_default();
        let chat_id = message.chat.id.0;
        let _guard = self
            .chat_locks
            .hold((owner_user_id, connection_id.to_owned(), chat_id))
            .await;
        let Some(settings) = self.active_settings(owner_user_id).await? else {
            return Ok(());
        };
        if !self
            .can_send(owner_user_id, connection_id, chat_id, happened_at)
            .await?
        {
            return Ok(());
        }
        if let Err(error) = self
            .send(&Target::reply_to(message), &settings.content())
            .await
        {
            if !error.is_business_peer_invalid() {
                tracing::warn!(
                    "Failed to send auto responder in {}: {error}",
                    log_tail(Some(connection_id))
                );
                return Ok(());
            }
            return self.forget_unreachable_chat(connection_id, &error).await;
        }
        self.db
            .auto_responder
            .mark_chat(
                owner_user_id,
                connection_id,
                chat_id,
                ChatMark::AutoReplySent,
                Timestamp::now(),
            )
            .await
    }

    async fn forget_unreachable_chat(
        &self,
        connection_id: &str,
        failure: &paperplane::Error,
    ) -> Result<()> {
        if failure.is_business_connection_invalid() {
            return self.business.unregister(connection_id).await;
        }
        self.connections.mark_unverified(connection_id);
        Ok(())
    }

    pub async fn send_preview(&self, chat_id: i64, content: &ResponderContent) -> Result<Message> {
        Ok(self.send(&Target::chat(chat_id), content).await?)
    }

    async fn send(
        &self,
        target: &Target,
        content: &ResponderContent,
    ) -> std::result::Result<Message, paperplane::Error> {
        let text = content.text.clone().unwrap_or_default();
        let formatted = FormattedText::with_entities(text, content.entities.iter().cloned());
        let markup = reply_buttons(&content.buttons);
        let chat = ChatId(target.chat_id);
        macro_rules! addressed {
            ($request:expr) => {{
                let mut request = $request;
                if let Some(markup) = markup.clone() {
                    request = request.reply_markup(markup);
                }
                if let Some(connection_id) = &target.business_connection_id {
                    request = request.business_connection_id(connection_id);
                }
                if let Some(topic_id) = target.direct_messages_topic_id {
                    request = request.direct_messages_topic_id(topic_id);
                }
                request.await
            }};
        }
        match (content.media_kind.as_deref(), content.media_file_id.clone()) {
            (Some(PHOTO_KIND), Some(file_id)) => {
                addressed!(
                    self.bot
                        .send_photo(chat, InputFile::file_id(file_id))
                        .caption(formatted)
                )
            }
            (Some(ANIMATION_KIND), Some(file_id)) => {
                addressed!(
                    self.bot
                        .send_animation(chat, InputFile::file_id(file_id))
                        .caption(formatted)
                )
            }
            _ => addressed!(self.bot.send_message(chat, formatted)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_buttons_with_optional_color() {
        let buttons =
            parse_buttons("Сайт - https://example.com - зелёный\n\nКанал - tg://resolve?domain=x")
                .expect("valid");
        assert_eq!(buttons.len(), 2);
        assert_eq!(buttons[0].style.as_deref(), Some("success"));
        assert_eq!(buttons[1].style, None);
    }

    #[test]
    fn rejects_malformed_buttons() {
        assert!(parse_buttons("only text").is_none());
        assert!(parse_buttons("A - ftp://x").is_none());
        assert!(parse_buttons("A - https://x.com - фиолетовый").is_none());
    }
}
