mod attachments;
mod avatars;
mod entry;
mod reports;
pub mod snapshot;

use std::collections::{HashMap, HashSet, hash_map::Entry};
use std::sync::Arc;
use std::time::Duration;

use paperplane::Html;
use paperplane::types::{BusinessMessagesDeleted, ChatId, InputFile, InputMediaPhoto, Message};

pub use attachments::{AttachmentSender, Caption};
pub use entry::{LogEntry, LogMedia};

use self::reports::BulkDeletionReport;
use self::snapshot::{render, sender};
use crate::error::{Result, TelegramFailure};
use crate::services::access::AccessControl;
use crate::services::business::{BusinessHub, DeliveryPolicy};
use crate::services::profiles::UserProfiles;
use crate::services::zones::OwnerZones;
use crate::state::connections::ConnectionRegistry;
use crate::state::message_store::{MessageStore, StoreResult};
use crate::state::snapshot::{ChatKey, ChatPhotoState, MessageSnapshot};
use crate::telegram::delivery::{Delivery, Outgoing, Target};
use crate::ui::keyboards;
use crate::ui::texts::{EMOJI_ALERT, EMOJI_CONTENT, EMOJI_PROFILE};
use crate::util::limits::WindowLimiter;
use crate::util::text::log_tail;
use crate::util::time::Timestamp;

const CHAT_WIPE_MIN_MESSAGES: usize = 5;
const DELETED_MEDIA_LIMIT: usize = 10;
const CHAT_LOG_LIMIT_PER_WINDOW: u32 = 20;
const CHAT_LOG_WINDOW: Duration = Duration::from_secs(60);
const CHAT_LOG_KEY_LIMIT: usize = 20_000;

type ChatSlot = (String, i64);

pub struct LoggerDeps {
    pub delivery: Arc<Delivery>,
    pub connections: Arc<ConnectionRegistry>,
    pub messages: Arc<MessageStore>,
    pub business: Arc<BusinessHub>,
    pub policy: Arc<DeliveryPolicy>,
    pub zones: Arc<OwnerZones>,
    pub profiles: Arc<UserProfiles>,
    pub access: Arc<AccessControl>,
    pub attachments: Arc<AttachmentSender>,
}

pub struct BusinessLogger {
    deps: LoggerDeps,
    chat_budget: WindowLimiter<ChatSlot>,
}

impl BusinessLogger {
    pub fn new(deps: LoggerDeps) -> Self {
        Self {
            deps,
            chat_budget: WindowLimiter::new(
                CHAT_LOG_LIMIT_PER_WINDOW,
                CHAT_LOG_WINDOW,
                CHAT_LOG_KEY_LIMIT,
            ),
        }
    }

    pub async fn record_new(&self, message: &Message) -> Result<Option<Arc<MessageSnapshot>>> {
        let deps = &self.deps;
        let connection_id = message
            .business_connection_id
            .as_deref()
            .unwrap_or_default();
        if !deps.business.ensure_registered(connection_id).await? {
            return Ok(None);
        }
        let snapshot = Arc::new(snapshot::build(message, &deps.connections));
        if snapshot.is_owner_message {
            if let Some(user) = &message.from {
                deps.profiles.sync(user, None).await?;
            }
        } else if deps
            .access
            .active_ban(snapshot.sender_user_id, snapshot.sender_username.as_deref())
            .await?
            .is_some()
            || !deps.policy.should_deliver_outgoing(connection_id).await?
            || !deps.connections.is_verified(connection_id)
            || matches!(
                deps.messages.store(Arc::clone(&snapshot)),
                StoreResult::Ignored
            )
        {
            return Ok(None);
        }
        self.handle_avatar_change(message).await?;
        Ok(Some(snapshot))
    }

    pub async fn handle_edited(&self, message: &Message) -> Result<()> {
        let deps = &self.deps;
        let connection_id = message
            .business_connection_id
            .as_deref()
            .unwrap_or_default();
        if !deps.business.ensure_registered(connection_id).await? {
            return Ok(());
        }
        let snapshot = Arc::new(snapshot::build(message, &deps.connections));
        if snapshot.is_owner_message {
            if let Some(user) = &message.from {
                deps.profiles.sync(user, None).await?;
            }
            return self.handle_avatar_change(message).await;
        }
        if !deps
            .policy
            .should_deliver_actor_log(
                connection_id,
                snapshot.sender_user_id,
                snapshot.sender_username.as_deref(),
            )
            .await?
            || !deps.connections.is_verified(connection_id)
        {
            return Ok(());
        }
        let previous = match deps.messages.store(Arc::clone(&snapshot)) {
            StoreResult::Inserted => None,
            StoreResult::Replaced(previous) => Some(previous),
            StoreResult::Ignored => return Ok(()),
        };
        self.handle_avatar_change(message).await?;
        if deps.messages.is_prank_message(&snapshot.key())
            || !self.within_chat_budget(connection_id, message.chat.id.0)
        {
            return Ok(());
        }
        let owner = deps.connections.owner_of(connection_id);
        let edited_at = snapshot.edit_date.unwrap_or_else(Timestamp::now);
        let text = format!(
            "{EMOJI_ALERT} Изменено сообщение от {}\n\n<b>Было</b>\n<blockquote>{}</blockquote>\n\n<b>Стало</b>\n<blockquote>{}</blockquote>\n\n{}",
            render::first_name_link(&snapshot),
            render::quote_text(previous.as_deref(), render::QUOTE_LIMIT),
            render::quote_text(Some(&snapshot), render::QUOTE_LIMIT),
            deps.zones.date_line(Some(edited_at), owner).await
        );
        self.send_connection_entry(
            connection_id,
            LogEntry::with_optional_media(text, LogMedia::of_snapshot(&snapshot)),
            Some(&snapshot),
        )
        .await
        .map(drop)
    }

    fn within_chat_budget(&self, connection_id: &str, chat_id: i64) -> bool {
        let allowed = self.chat_budget.allow((connection_id.to_owned(), chat_id));
        if !allowed {
            tracing::debug!(
                "Log budget of chat {chat_id} in {} is exhausted",
                log_tail(Some(connection_id))
            );
        }
        allowed
    }

    pub async fn handle_deleted(&self, deleted: &BusinessMessagesDeleted) -> Result<()> {
        let deps = &self.deps;
        let connection_id = deleted.business_connection_id.as_str();
        let chat = ChatKey::new(connection_id, deleted.chat.id.0);
        if !deps.business.ensure_registered(connection_id).await? {
            return Ok(());
        }
        let removed = deps.messages.take_deleted(&chat, &deleted.message_ids);
        let mut snapshots = removed.snapshots;
        let owner = deps.connections.owner_of(connection_id);
        let mut allowed = HashMap::new();
        for snapshot in &snapshots {
            if snapshot.owner_user_id != owner {
                continue;
            }
            if let Entry::Vacant(entry) = allowed.entry(snapshot.sender_user_id) {
                entry.insert(
                    deps.policy
                        .should_deliver_actor_log(
                            connection_id,
                            snapshot.sender_user_id,
                            snapshot.sender_username.as_deref(),
                        )
                        .await?,
                );
            }
        }
        snapshots.retain(|snapshot| {
            snapshot.owner_user_id == owner && allowed[&snapshot.sender_user_id]
        });
        if snapshots.is_empty() || !self.within_chat_budget(connection_id, chat.chat_id) {
            return Ok(());
        }
        if let [snapshot] = snapshots.as_slice()
            && deleted.message_ids.len() == 1
        {
            return self
                .log_single_deletion(connection_id, snapshot, owner)
                .await;
        }
        let author = common_author(&snapshots);
        let report = self
            .bulk_report(
                author,
                &snapshots,
                removed
                    .cleared_chat_size
                    .is_some_and(|count| count >= CHAT_WIPE_MIN_MESSAGES),
                owner,
            )
            .await;
        let rich_html = report.rich_html(deps.zones.zone_of(owner).await);
        if self
            .send_connection_entry(
                connection_id,
                LogEntry::Rich {
                    text: report.text(),
                    rich_html,
                },
                author,
            )
            .await?
        {
            self.send_deleted_media(connection_id, &snapshots).await;
        }
        Ok(())
    }

    async fn log_single_deletion(
        &self,
        connection_id: &str,
        snapshot: &MessageSnapshot,
        owner: Option<i64>,
    ) -> Result<()> {
        let deps = &self.deps;
        let text = format!(
            "{EMOJI_ALERT} Удалено сообщение от {}\n\n<blockquote>{}</blockquote>\n\n{}",
            render::first_name_link(snapshot),
            render::quote_text(Some(snapshot), render::QUOTE_LIMIT),
            deps.zones.date_line(Some(Timestamp::now()), owner).await
        );
        self.send_connection_entry(
            connection_id,
            LogEntry::with_optional_media(text, LogMedia::savable_of(snapshot)),
            Some(snapshot),
        )
        .await
        .map(drop)
    }

    async fn bulk_report<'a>(
        &self,
        author: Option<&MessageSnapshot>,
        snapshots: &'a [MessageSnapshot],
        wiped: bool,
        owner: Option<i64>,
    ) -> BulkDeletionReport<'a> {
        let headline = if wiped {
            " Переписка очищена"
        } else {
            " Удалено несколько сообщений"
        };
        let mut summary_lines = vec![format!(
            "{EMOJI_CONTENT} Сообщений в отчёте: <b>{}</b>",
            snapshots.len()
        )];
        if let Some(author) = author {
            summary_lines.push(format!(
                "{EMOJI_PROFILE} Автор: {}",
                render::first_name_link(author)
            ));
        } else {
            summary_lines.push(format!(
                "{EMOJI_PROFILE} Авторы: {}",
                distinct_authors(snapshots)
            ));
        }
        BulkDeletionReport {
            headline: format!("{EMOJI_ALERT}{headline}"),
            summary_lines,
            snapshots,
            date_line: self
                .deps
                .zones
                .date_line(Some(Timestamp::now()), owner)
                .await,
        }
    }

    async fn send_deleted_media(&self, connection_id: &str, snapshots: &[MessageSnapshot]) {
        let Some(chat_id) = self.deps.connections.target_chat_of(connection_id) else {
            return;
        };
        let mut sent = 0;
        for snapshot in snapshots {
            if sent >= DELETED_MEDIA_LIMIT {
                return;
            }
            let Some(media) = LogMedia::savable_of(snapshot) else {
                continue;
            };
            let caption = format!(
                "{EMOJI_CONTENT} Удалённое вложение от {}",
                render::first_name_link(snapshot)
            );
            let entry = LogEntry::Media {
                text: caption,
                media,
            };
            match self.send_entry(chat_id, &entry, Some(snapshot)).await {
                Ok(()) => sent += 1,
                Err(error) => {
                    tracing::warn!(
                        "Failed to resend deleted media in {}: {error}",
                        log_tail(Some(connection_id))
                    );
                }
            }
        }
    }

    async fn send_connection_entry(
        &self,
        connection_id: &str,
        entry: LogEntry,
        author: Option<&MessageSnapshot>,
    ) -> Result<bool> {
        let deps = &self.deps;
        if !deps.policy.should_deliver_outgoing(connection_id).await? {
            return Ok(false);
        }
        let Some(chat_id) = deps.business.target_chat(connection_id).await? else {
            return Ok(false);
        };
        match self.send_entry(chat_id, &entry, author).await {
            Ok(()) => Ok(true),
            Err(error) => {
                tracing::warn!(
                    "Failed to send log entry for {}: {error}",
                    log_tail(Some(connection_id))
                );
                Ok(false)
            }
        }
    }

    async fn send_entry(
        &self,
        chat_id: i64,
        entry: &LogEntry,
        author: Option<&MessageSnapshot>,
    ) -> Result<()> {
        let deps = &self.deps;
        let send = async |outgoing: Outgoing| match entry {
            LogEntry::Media { text, media } if !media.kind.is_log_media() => {
                deps.delivery
                    .send_html(&Target::chat(chat_id), text, outgoing)
                    .await?;
                deps.attachments
                    .send(chat_id, media, &Caption::Absent, &Outgoing::default())
                    .await
            }
            LogEntry::Media { text, media } => {
                deps.attachments
                    .send_log(chat_id, media, text, &outgoing)
                    .await
            }
            LogEntry::Rich { text, rich_html } => deps
                .delivery
                .send_rich(chat_id, rich_html, text, outgoing)
                .await
                .map(drop),
            LogEntry::Text(text) => deps
                .delivery
                .send_html(&Target::chat(chat_id), text, outgoing)
                .await
                .map(drop),
        };
        let markup = author.and_then(|s| {
            let id = s.sender_user_id.filter(|id| *id > 0)?;
            Some(keyboards::message_author(id, s.sender_username.as_deref()))
        });
        let has_button = markup.is_some();
        let outgoing = Outgoing {
            markup,
            disable_preview: true,
        };
        match Box::pin(send(outgoing)).await {
            Err(error) if has_button && error.is_profile_button_rejected() => {
                tracing::warn!("Telegram rejected the author button, sending the log without it");
                Box::pin(send(Outgoing::without_preview())).await
            }
            result => result,
        }
    }

    async fn handle_avatar_change(&self, message: &Message) -> Result<()> {
        let Some(current) = avatars::extract_chat_photo(message) else {
            return Ok(());
        };
        let deps = &self.deps;
        let connection_id = message
            .business_connection_id
            .as_deref()
            .unwrap_or_default();
        let chat = ChatKey::new(connection_id, message.chat.id.0);
        let owner = deps.connections.owner_of(connection_id);
        let Some(previous) = deps
            .messages
            .replace_chat_photo(chat, owner, current.clone())
        else {
            return Ok(());
        };
        if previous.file_unique_id == current.file_unique_id
            || !deps
                .policy
                .should_deliver_actor_log(
                    connection_id,
                    sender::sender_id(message),
                    sender::sender_username(message),
                )
                .await?
        {
            return Ok(());
        }
        let happened_at = Timestamp::from_unix(message.date.0);
        let text = format!(
            "{EMOJI_ALERT} Новое фото профиля: {}\n\n{}",
            sender::actor_link(message),
            deps.zones.date_line(Some(happened_at), owner).await
        );
        if deps
            .business
            .send_connection_message(connection_id, &text)
            .await?
        {
            self.send_avatar_pair(connection_id, &previous, &current)
                .await;
        }
        Ok(())
    }

    async fn send_avatar_pair(
        &self,
        connection_id: &str,
        previous: &ChatPhotoState,
        current: &ChatPhotoState,
    ) {
        let Some(chat_id) = self.deps.connections.target_chat_of(connection_id) else {
            return;
        };
        let bot = self.deps.delivery.bot();
        let chat = ChatId(chat_id);
        let sent = match (&previous.file_id, &current.file_id) {
            (Some(old), Some(new)) => {
                let media = [
                    InputMediaPhoto::new(old.clone())
                        .caption(Html(avatars::OLD_AVATAR_CAPTION.to_owned())),
                    InputMediaPhoto::new(new.clone())
                        .caption(Html(avatars::NEW_AVATAR_CAPTION.to_owned())),
                ];
                bot.send_media_group(chat, media).await.map(drop)
            }
            (None, None) => return,
            (Some(file), None) | (None, Some(file)) => {
                let caption = if current.file_id.is_some() {
                    avatars::NEW_AVATAR_CAPTION
                } else {
                    avatars::OLD_AVATAR_CAPTION
                };
                bot.send_photo(chat, InputFile::file_id(file.clone()))
                    .caption(Html(caption.to_owned()))
                    .await
                    .map(drop)
            }
        };
        if let Err(error) = sent {
            tracing::warn!("Failed to send avatar change photos: {error}");
        }
    }
}

fn common_author(snapshots: &[MessageSnapshot]) -> Option<&MessageSnapshot> {
    let first = snapshots.first()?;
    let id = first.sender_user_id?;
    snapshots
        .iter()
        .all(|s| s.sender_user_id == Some(id))
        .then_some(first)
}

fn distinct_authors(snapshots: &[MessageSnapshot]) -> String {
    let mut seen = HashSet::new();
    let mut links = Vec::new();
    for snapshot in snapshots {
        let author = (snapshot.sender_user_id, snapshot.sender_name.as_str());
        if seen.insert(author) {
            links.push(render::first_name_link(snapshot));
        }
    }
    links.join(", ")
}
