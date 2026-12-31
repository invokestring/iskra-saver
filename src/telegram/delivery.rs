use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use paperplane::types::{
    ChatId, InlineKeyboardMarkup, InputFile, InputRichMessage, LinkPreviewOptions, Message,
};
use paperplane::{Bot, Html};

use super::photos;
use super::reachability::Reachability;
use super::screen_media::{MediaKind, ScreenMedia};
use crate::config::Paths;
use crate::db::Database;
use crate::error::{Result, TelegramFailure};
use crate::util::html::strip_tags;
use crate::util::limits::KeyedLocks;
use crate::util::text::truncate_plain;

pub const CAPTION_LIMIT: usize = 1024;
pub const TEXT_LIMIT: usize = 4096;

type TelegramResult<T> = std::result::Result<T, paperplane::Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub chat_id: i64,
    pub business_connection_id: Option<String>,
    pub direct_messages_topic_id: Option<i64>,
}

impl Target {
    pub fn chat(chat_id: i64) -> Self {
        Self {
            chat_id,
            business_connection_id: None,
            direct_messages_topic_id: None,
        }
    }

    pub fn reply_to(message: &Message) -> Self {
        Self {
            chat_id: message.chat.id.0,
            business_connection_id: message.business_connection_id.clone(),
            direct_messages_topic_id: message
                .direct_messages_topic
                .as_ref()
                .map(|topic| topic.topic_id),
        }
    }

    fn is_private_bot_chat(&self) -> bool {
        self.chat_id > 0
            && self.business_connection_id.is_none()
            && self.direct_messages_topic_id.is_none()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Outgoing {
    pub markup: Option<InlineKeyboardMarkup>,
    pub disable_preview: bool,
}

impl Outgoing {
    pub fn with_markup(markup: InlineKeyboardMarkup) -> Self {
        Self {
            markup: Some(markup),
            disable_preview: false,
        }
    }

    pub fn without_preview() -> Self {
        Self {
            markup: None,
            disable_preview: true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Formatting {
    Html,
    Plain,
}

impl Formatting {
    fn apply(self, text: &str) -> paperplane::FormattedText {
        match self {
            Self::Html => Html(text.to_owned()).into(),
            Self::Plain => text.to_owned().into(),
        }
    }
}

pub fn largest_file_id(message: &Message) -> Option<String> {
    if let Some(animation) = &message.animation {
        return Some(animation.file_id.clone());
    }
    if let Some(video) = &message.video {
        return Some(video.file_id.clone());
    }
    photos::largest(&message.photo).map(|size| size.file_id.clone())
}

pub fn plain_fallback(text: &str, limit: usize) -> String {
    truncate_plain(&strip_tags(text), limit)
}

struct CachedMedia {
    kind: MediaKind,
    file_id: String,
}

type ScreenFiles = HashMap<ScreenMedia, Option<Arc<CachedMedia>>>;

pub struct Delivery {
    bot: Bot,
    db: Arc<Database>,
    paths: Paths,
    reachability: Arc<Reachability>,
    screen_file_ids: Mutex<ScreenFiles>,
    upload_locks: KeyedLocks<ScreenMedia>,
}

impl Delivery {
    pub fn new(bot: Bot, db: Arc<Database>, paths: Paths, reachability: Arc<Reachability>) -> Self {
        Self {
            bot,
            db,
            paths,
            reachability,
            screen_file_ids: Mutex::default(),
            upload_locks: KeyedLocks::new(),
        }
    }

    pub fn bot(&self) -> &Bot {
        &self.bot
    }

    pub async fn send_screen(
        &self,
        chat_id: i64,
        text: &str,
        media: Option<ScreenMedia>,
        markup: Option<InlineKeyboardMarkup>,
    ) -> Result<Message> {
        let target = Target::chat(chat_id);
        if let Some(media) = media
            && let Some(sent) = self
                .send_screen_media(&target, text, media, markup.as_ref())
                .await?
        {
            return Ok(sent);
        }
        self.send_html(
            &target,
            text,
            Outgoing {
                markup,
                disable_preview: false,
            },
        )
        .await
    }

    pub async fn send_html(
        &self,
        target: &Target,
        text: &str,
        outgoing: Outgoing,
    ) -> Result<Message> {
        let outcome = match self
            .send_message(target, text, Formatting::Html, &outgoing)
            .await
        {
            Err(error) if error.is_entity_text_invalid() || error.is_message_too_long() => {
                tracing::warn!(
                    "Text rejected for chat {}, retrying as plain text: {error}",
                    target.chat_id
                );
                let plain = plain_fallback(text, TEXT_LIMIT);
                self.send_message(target, &plain, Formatting::Plain, &outgoing)
                    .await
            }
            outcome => outcome,
        };
        Ok(self.track_delivery(target, outcome).await?)
    }

    async fn track_delivery(
        &self,
        target: &Target,
        outcome: TelegramResult<Message>,
    ) -> TelegramResult<Message> {
        if target.is_private_bot_chat() {
            match &outcome {
                Ok(_) => self.reachability.mark_reachable_chat(target.chat_id).await,
                Err(error) if error.is_bot_blocked() => {
                    self.reachability.mark_blocked_chat(target.chat_id).await
                }
                Err(_) => {}
            }
        }
        outcome
    }

    pub async fn send_rich(
        &self,
        chat_id: i64,
        rich_html: &str,
        fallback_html: &str,
        outgoing: Outgoing,
    ) -> Result<Message> {
        let mut rich = InputRichMessage::new();
        rich.html = Some(rich_html.to_owned());
        rich.skip_entity_detection = Some(true);
        let mut request = self.bot.send_rich_message(ChatId(chat_id), rich);
        if let Some(markup) = &outgoing.markup {
            request = request.reply_markup(markup.clone());
        }
        match request.await {
            Err(error) if error.is_bad_request() && !error.is_profile_button_rejected() => {
                tracing::warn!(
                    "Rich message rejected for chat {chat_id}, sending regular HTML: {error}"
                );
                self.send_html(&Target::chat(chat_id), fallback_html, outgoing)
                    .await
            }
            outcome => Ok(self.track_delivery(&Target::chat(chat_id), outcome).await?),
        }
    }

    pub async fn edit_html(
        &self,
        target: &Target,
        message_id: i64,
        text: &str,
        outgoing: Outgoing,
    ) -> bool {
        let error = match self
            .edit_message(target, message_id, text, Formatting::Html, &outgoing)
            .await
        {
            Ok(()) => return true,
            Err(error) if error.is_message_not_modified() => return true,
            Err(error) => error,
        };
        if !error.is_entity_text_invalid() {
            tracing::debug!(
                "Edit of message {message_id} in {} failed: {error}",
                target.chat_id
            );
            return false;
        }
        let plain = plain_fallback(text, TEXT_LIMIT);
        match self
            .edit_message(target, message_id, &plain, Formatting::Plain, &outgoing)
            .await
        {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!("Failed to edit a message even without HTML: {error}");
                false
            }
        }
    }

    pub async fn replace_message(
        &self,
        message: &Message,
        text: &str,
        media: Option<ScreenMedia>,
        markup: Option<InlineKeyboardMarkup>,
    ) -> Result<Message> {
        let chat_id = message.chat.id.0;
        if let Err(error) = self
            .bot
            .delete_message(ChatId(chat_id), message.message_id)
            .await
        {
            tracing::debug!(
                "Could not delete message {} in {chat_id} before replacing it: {error}",
                message.message_id
            );
            let outgoing = Outgoing {
                markup: markup.clone(),
                disable_preview: false,
            };
            if media.is_none()
                && self
                    .edit_html(&Target::chat(chat_id), message.message_id, text, outgoing)
                    .await
            {
                return Ok(message.clone());
            }
        }
        self.send_screen(chat_id, text, media, markup).await
    }

    pub async fn answer_callback(
        &self,
        callback_query_id: &str,
        text: Option<&str>,
        show_alert: bool,
    ) -> Result<()> {
        let mut request = self.bot.answer_callback_query(callback_query_id);
        if let Some(text) = text {
            request = request.text(text);
        }
        if show_alert {
            request = request.show_alert(true);
        }
        match request.await {
            Ok(_) => Ok(()),
            Err(error) if error.is_stale_callback() => {
                tracing::debug!("Ignored stale callback query answer: {error}");
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }

    pub async fn delete_quietly(&self, chat_id: i64, message_id: i64) {
        if let Err(error) = self.bot.delete_message(ChatId(chat_id), message_id).await {
            tracing::debug!("Could not delete message {message_id} in chat {chat_id}: {error}");
        }
    }

    pub async fn send_document(
        &self,
        chat_id: i64,
        payload: Vec<u8>,
        file_name: &str,
        caption: &str,
    ) -> Result<()> {
        self.bot
            .send_document(ChatId(chat_id), InputFile::bytes(file_name, payload))
            .caption(caption)
            .await?;
        Ok(())
    }

    async fn send_message(
        &self,
        target: &Target,
        text: &str,
        formatting: Formatting,
        outgoing: &Outgoing,
    ) -> TelegramResult<Message> {
        let mut request = self
            .bot
            .send_message(ChatId(target.chat_id), formatting.apply(text));
        if let Some(connection_id) = &target.business_connection_id {
            request = request.business_connection_id(connection_id);
        }
        if let Some(topic_id) = target.direct_messages_topic_id {
            request = request.direct_messages_topic_id(topic_id);
        }
        if let Some(markup) = &outgoing.markup {
            request = request.reply_markup(markup.clone());
        }
        if outgoing.disable_preview {
            request = request.link_preview_options(LinkPreviewOptions::new().is_disabled(true));
        }
        request.await
    }

    async fn edit_message(
        &self,
        target: &Target,
        message_id: i64,
        text: &str,
        formatting: Formatting,
        outgoing: &Outgoing,
    ) -> TelegramResult<()> {
        let mut request = self
            .bot
            .edit_message_text()
            .chat_id(ChatId(target.chat_id))
            .message_id(message_id)
            .text(formatting.apply(text));
        if let Some(connection_id) = &target.business_connection_id {
            request = request.business_connection_id(connection_id);
        }
        if let Some(markup) = &outgoing.markup {
            request = request.reply_markup(markup.clone());
        }
        if outgoing.disable_preview {
            request = request.link_preview_options(LinkPreviewOptions::new().is_disabled(true));
        }
        request.await.map(drop)
    }

    async fn send_screen_media(
        &self,
        target: &Target,
        text: &str,
        media: ScreenMedia,
        markup: Option<&InlineKeyboardMarkup>,
    ) -> Result<Option<Message>> {
        if strip_tags(text).chars().count() > CAPTION_LIMIT {
            return Ok(None);
        }
        let shot = |kind| MediaShot {
            target,
            kind,
            caption: text,
            markup,
        };
        loop {
            let cached = self.lock_file_ids().get(&media).cloned().flatten();
            if let Some(cached) = cached {
                let file = InputFile::file_id(cached.file_id.clone());
                match self.send_media(&shot(cached.kind), file).await {
                    Ok(sent) => return Ok(Some(sent)),
                    Err(error) if error.is_file_reference_invalid() => {
                        let mut files = self.lock_file_ids();
                        if files
                            .get(&media)
                            .and_then(Option::as_ref)
                            .is_some_and(|active| Arc::ptr_eq(active, &cached))
                        {
                            files.insert(media, None);
                        }
                    }
                    Err(error) if error.is_message_too_long() => return Ok(None),
                    Err(error) => return Err(error.into()),
                }
            }

            let _upload = self.upload_locks.hold(media).await;
            let stored = self.lock_file_ids().get(&media).cloned();
            if matches!(stored, Some(Some(_))) {
                continue;
            }
            let Some(path) = media.resolve(&self.paths).await? else {
                return Ok(None);
            };
            let kind = MediaKind::of(&path);
            if stored.is_none()
                && let Some(file_id) = self.db.settings.get(&media.setting_key()).await?
            {
                self.remember_file_id(media, kind, file_id);
                continue;
            }
            let sent = match self.send_media(&shot(kind), InputFile::path(&path)).await {
                Ok(sent) => sent,
                Err(error) if error.is_bad_request() => {
                    tracing::warn!("Telegram rejected screen media {}: {error}", media.key());
                    return Ok(None);
                }
                Err(error) => return Err(error.into()),
            };
            if let Some(file_id) = largest_file_id(&sent) {
                if let Err(error) = self.db.settings.set(&media.setting_key(), &file_id).await {
                    tracing::warn!("Could not persist media id of {}: {error}", media.key());
                }
                self.remember_file_id(media, kind, file_id);
            }
            return Ok(Some(sent));
        }
    }

    fn remember_file_id(&self, media: ScreenMedia, kind: MediaKind, file_id: String) {
        self.lock_file_ids()
            .insert(media, Some(Arc::new(CachedMedia { kind, file_id })));
    }

    fn lock_file_ids(&self) -> std::sync::MutexGuard<'_, ScreenFiles> {
        self.screen_file_ids
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    async fn send_media(&self, shot: &MediaShot<'_>, file: InputFile) -> TelegramResult<Message> {
        let outcome = match shot
            .dispatch(&self.bot, file.clone(), Formatting::Html)
            .await
        {
            Err(error) if error.is_entity_text_invalid() => {
                tracing::warn!(
                    "HTML caption rejected for screen media, retrying without formatting: {error}"
                );
                shot.dispatch(&self.bot, file, Formatting::Plain).await
            }
            outcome => outcome,
        };
        self.track_delivery(shot.target, outcome).await
    }
}

struct MediaShot<'a> {
    target: &'a Target,
    kind: MediaKind,
    caption: &'a str,
    markup: Option<&'a InlineKeyboardMarkup>,
}

macro_rules! addressed {
    ($request:expr, $shot:expr, $caption:expr) => {{
        let mut request = $request.caption($caption);
        if let Some(connection_id) = &$shot.target.business_connection_id {
            request = request.business_connection_id(connection_id);
        }
        if let Some(topic_id) = $shot.target.direct_messages_topic_id {
            request = request.direct_messages_topic_id(topic_id);
        }
        if let Some(markup) = $shot.markup {
            request = request.reply_markup(markup.clone());
        }
        request.await
    }};
}

impl MediaShot<'_> {
    async fn dispatch(
        &self,
        bot: &Bot,
        file: InputFile,
        formatting: Formatting,
    ) -> TelegramResult<Message> {
        let caption = match formatting {
            Formatting::Html => formatting.apply(self.caption),
            Formatting::Plain => formatting.apply(&strip_tags(self.caption)),
        };
        let chat = ChatId(self.target.chat_id);
        match self.kind {
            MediaKind::Photo => addressed!(bot.send_photo(chat, file), self, caption),
            MediaKind::Animation => addressed!(bot.send_animation(chat, file), self, caption),
            MediaKind::Video => addressed!(
                bot.send_video(chat, file).supports_streaming(true),
                self,
                caption
            ),
        }
    }
}
