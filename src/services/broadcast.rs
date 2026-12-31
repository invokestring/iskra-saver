use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures_util::StreamExt;
use futures_util::stream;
use paperplane::Bot;
use paperplane::FormattedText;
use paperplane::types::{
    ChatId, InlineKeyboardMarkup, InputFile, Message, MessageEntity, MessageEntityType,
};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::{Result, TelegramFailure};
use crate::models::user::BroadcastTarget;
use crate::telegram::reachability::Reachability;
use crate::ui::actions::BroadcastStyle;
use crate::ui::keyboards;
use crate::util::text::utf16_to_byte_index;
use crate::util::url_rules::is_supported_button_url;

const PARALLELISM: usize = 8;
const EMPTY_LABEL: &str = "·";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BroadcastMedia {
    Photo,
    Video,
    Animation,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BroadcastButton {
    pub text: String,
    pub emoji_id: Option<String>,
    pub url: Option<String>,
    pub style: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BroadcastDraft {
    pub text: Option<String>,
    pub entities: Vec<MessageEntity>,
    pub media: Option<(BroadcastMedia, String)>,
    pub button: Option<BroadcastButton>,
}

impl BroadcastDraft {
    fn markup(&self) -> Option<InlineKeyboardMarkup> {
        let button = self.button.as_ref()?;
        let url = button
            .url
            .as_deref()
            .filter(|url| is_supported_button_url(url))?;
        if button.text.is_empty() && button.emoji_id.is_none() {
            return None;
        }
        let label = if button.text.is_empty() {
            EMPTY_LABEL
        } else {
            button.text.as_str()
        };
        let style = button
            .style
            .as_deref()
            .and_then(BroadcastStyle::from_stored)
            .and_then(BroadcastStyle::button_style);
        Some(keyboards::markup([vec![keyboards::link(
            label,
            url,
            button.emoji_id.as_deref(),
            style,
        )]]))
    }
}

pub fn strip_first_custom_emoji(
    text: &str,
    entities: &[MessageEntity],
) -> (String, Option<String>) {
    let found = entities.iter().find(|entity| {
        entity.kind == MessageEntityType::CustomEmoji && entity.custom_emoji_id.is_some()
    });
    let Some(entity) = found else {
        return (text.to_owned(), None);
    };
    let start = utf16_to_byte_index(text, usize::try_from(entity.offset).unwrap_or_default());
    let end = utf16_to_byte_index(
        text,
        usize::try_from(entity.offset + entity.length).unwrap_or_default(),
    );
    let remaining = format!("{}{}", &text[..start], &text[end..]);
    (remaining.trim().to_owned(), entity.custom_emoji_id.clone())
}

#[derive(Debug, Default)]
struct BroadcastTally {
    success: AtomicUsize,
    failed: AtomicUsize,
    skipped_banned: AtomicUsize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BroadcastReport {
    pub success: usize,
    pub failed: usize,
    pub skipped_banned: usize,
}

impl BroadcastTally {
    fn report(&self) -> BroadcastReport {
        BroadcastReport {
            success: self.success.load(Ordering::Relaxed),
            failed: self.failed.load(Ordering::Relaxed),
            skipped_banned: self.skipped_banned.load(Ordering::Relaxed),
        }
    }
}

pub struct Broadcaster {
    pub bot: Bot,
    pub db: Arc<Database>,
    pub reachability: Arc<Reachability>,
}

impl Broadcaster {
    pub async fn deliver(
        &self,
        chat_id: i64,
        draft: &BroadcastDraft,
    ) -> std::result::Result<Message, paperplane::Error> {
        let formatted = FormattedText::with_entities(
            draft.text.clone().unwrap_or_default(),
            draft.entities.iter().cloned(),
        );
        let markup = draft.markup();
        let chat = ChatId(chat_id);
        macro_rules! with_markup {
            ($request:expr) => {{
                let mut request = $request;
                if let Some(markup) = markup {
                    request = request.reply_markup(markup);
                }
                request.await
            }};
        }
        match &draft.media {
            Some((BroadcastMedia::Photo, file_id)) => {
                with_markup!(
                    self.bot
                        .send_photo(chat, InputFile::file_id(file_id.clone()))
                        .caption(formatted)
                )
            }
            Some((BroadcastMedia::Video, file_id)) => {
                with_markup!(
                    self.bot
                        .send_video(chat, InputFile::file_id(file_id.clone()))
                        .caption(formatted)
                )
            }
            Some((BroadcastMedia::Animation, file_id)) => {
                with_markup!(
                    self.bot
                        .send_animation(chat, InputFile::file_id(file_id.clone()))
                        .caption(formatted)
                )
            }
            None => with_markup!(self.bot.send_message(chat, formatted)),
        }
    }

    pub async fn run(&self, draft: &BroadcastDraft) -> Result<BroadcastReport> {
        let targets = self.db.users.broadcast_targets().await?;
        let tally = BroadcastTally::default();
        stream::iter(targets)
            .for_each_concurrent(PARALLELISM, |target| {
                let tally = &tally;
                async move {
                    if let Err(error) = self.deliver_counting(&target, draft, tally).await {
                        tracing::warn!(
                            "Broadcast to {} was not attempted: {error}",
                            target.user_id
                        );
                        tally.failed.fetch_add(1, Ordering::Relaxed);
                    }
                }
            })
            .await;
        Ok(tally.report())
    }

    async fn deliver_counting(
        &self,
        target: &BroadcastTarget,
        draft: &BroadcastDraft,
        tally: &BroadcastTally,
    ) -> Result<()> {
        if self
            .db
            .bans
            .resolve_active(Some(target.user_id), target.username.as_deref())
            .await?
            .is_some()
        {
            tally.skipped_banned.fetch_add(1, Ordering::Relaxed);
            return Ok(());
        }
        match self.deliver(target.chat_id, draft).await {
            Ok(_) => {
                self.reachability.mark_reachable_user(target.user_id).await;
                tally.success.fetch_add(1, Ordering::Relaxed);
            }
            Err(error) => {
                if error.is_bot_blocked() {
                    self.reachability.mark_blocked_user(target.user_id).await;
                } else {
                    tracing::warn!("Broadcast to {} failed: {error}", target.user_id);
                }
                tally.failed.fetch_add(1, Ordering::Relaxed);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_leading_custom_emoji_from_button_text() {
        let mut entity = MessageEntity::new(MessageEntityType::CustomEmoji, 0, 2);
        entity.custom_emoji_id = Some("42".into());
        let (text, emoji) = strip_first_custom_emoji("😀 Открыть", &[entity]);
        assert_eq!(text, "Открыть");
        assert_eq!(emoji.as_deref(), Some("42"));
    }
}
