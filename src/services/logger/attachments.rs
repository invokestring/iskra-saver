use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, PoisonError};

use lru::LruCache;
use paperplane::types::{ChatId, InputFile, Message};
use paperplane::{FormattedText, Html};

use super::entry::LogMedia;
use crate::error::{Result, TelegramFailure};
use crate::services::banners::{Banners, is_banner_kind};
use crate::state::snapshot::ContentKind;
use crate::telegram::delivery::{
    CAPTION_LIMIT, Delivery, Outgoing, largest_file_id, plain_fallback,
};
use crate::util::html::strip_tags;

const BANNER_FILE_CACHE_LIMIT: NonZeroUsize = NonZeroUsize::new(400).expect("non-zero cache size");

#[derive(Debug, Clone)]
pub enum Caption {
    Html(String),
    Plain(String),
    Absent,
}

impl Caption {
    pub fn for_log(text: &str) -> Self {
        if strip_tags(text).chars().count() <= CAPTION_LIMIT {
            Self::Html(text.to_owned())
        } else {
            Self::Plain(plain_fallback(text, CAPTION_LIMIT))
        }
    }

    fn formatted(&self) -> Option<FormattedText> {
        match self {
            Self::Html(text) => Some(Html(text.clone()).into()),
            Self::Plain(text) => Some(text.clone().into()),
            Self::Absent => None,
        }
    }
}

macro_rules! with_caption {
    ($request:expr, $caption:expr, $outgoing:expr) => {{
        let mut request = $request;
        if let Some(caption) = $caption.formatted() {
            request = request.caption(caption);
        }
        if let Some(markup) = &$outgoing.markup {
            request = request.reply_markup(markup.clone());
        }
        request.into_future()
    }};
}

#[derive(Clone)]
struct BannerRef {
    file_id: String,
    animated: bool,
}

pub struct AttachmentSender {
    delivery: Arc<Delivery>,
    banners: Arc<Banners>,
    banner_ids: Mutex<LruCache<String, BannerRef>>,
}

impl AttachmentSender {
    pub fn new(delivery: Arc<Delivery>, banners: Arc<Banners>) -> Self {
        Self {
            delivery,
            banners,
            banner_ids: Mutex::new(LruCache::new(BANNER_FILE_CACHE_LIMIT)),
        }
    }

    pub async fn send_log(
        &self,
        chat_id: i64,
        media: &LogMedia,
        text: &str,
        outgoing: &Outgoing,
    ) -> Result<()> {
        let caption = Caption::for_log(text);
        match self.send(chat_id, media, &caption, outgoing).await {
            Err(error) if matches!(caption, Caption::Html(_)) && error.is_entity_text_invalid() => {
                tracing::warn!(
                    "HTML caption rejected for log media, retrying without formatting: {error}"
                );
                self.send(
                    chat_id,
                    media,
                    &Caption::Plain(plain_fallback(text, CAPTION_LIMIT)),
                    outgoing,
                )
                .await
            }
            outcome => outcome,
        }
    }

    pub async fn send(
        &self,
        chat_id: i64,
        media: &LogMedia,
        caption: &Caption,
        outgoing: &Outgoing,
    ) -> Result<()> {
        if is_banner_kind(media.kind) && self.send_banner(chat_id, media, caption, outgoing).await?
        {
            return Ok(());
        }
        let bot = self.delivery.bot();
        let (chat, file) = (ChatId(chat_id), InputFile::file_id(media.file_id.clone()));
        let request = match media.kind {
            ContentKind::Photo => with_caption!(bot.send_photo(chat, file), caption, outgoing),
            ContentKind::Video => with_caption!(
                bot.send_video(chat, file).supports_streaming(true),
                caption,
                outgoing
            ),
            ContentKind::Audio => with_caption!(bot.send_audio(chat, file), caption, outgoing),
            ContentKind::Voice => with_caption!(bot.send_voice(chat, file), caption, outgoing),
            ContentKind::Document => {
                with_caption!(bot.send_document(chat, file), caption, outgoing)
            }
            ContentKind::Animation => {
                with_caption!(bot.send_animation(chat, file), caption, outgoing)
            }
            ContentKind::Sticker => bot.send_sticker(chat, file).into_future(),
            ContentKind::VideoNote => bot.send_video_note(chat, file).into_future(),
            ContentKind::Contact
            | ContentKind::Location
            | ContentKind::Poll
            | ContentKind::Text
            | ContentKind::Unknown => return Ok(()),
        };
        request.await?;
        Ok(())
    }

    async fn send_banner(
        &self,
        chat_id: i64,
        media: &LogMedia,
        caption: &Caption,
        outgoing: &Outgoing,
    ) -> Result<bool> {
        let key = media.file_id.clone();
        let cached = self.lock_ids().get(&key).cloned();
        if let Some(cached) = cached {
            if self
                .deliver(
                    chat_id,
                    InputFile::file_id(cached.file_id),
                    cached.animated,
                    caption,
                    outgoing,
                )
                .await?
                .is_some()
            {
                return Ok(true);
            }
            self.lock_ids().pop(&key);
        }
        let Some(banner) = self.banners.build(chat_id, &key, media.kind).await else {
            return Ok(false);
        };
        let upload = InputFile::bytes(banner.file_name.clone(), banner.payload);
        let Some(sent) = self
            .deliver(chat_id, upload, banner.animated, caption, outgoing)
            .await?
        else {
            return Ok(false);
        };
        if let Some(file_id) = largest_file_id(&sent) {
            self.lock_ids().put(
                key,
                BannerRef {
                    file_id,
                    animated: banner.animated,
                },
            );
        }
        Ok(true)
    }

    async fn deliver(
        &self,
        chat_id: i64,
        file: InputFile,
        animated: bool,
        caption: &Caption,
        outgoing: &Outgoing,
    ) -> Result<Option<Message>> {
        let bot = self.delivery.bot();
        let sent = if animated {
            with_caption!(bot.send_animation(ChatId(chat_id), file), caption, outgoing)
        } else {
            with_caption!(bot.send_photo(ChatId(chat_id), file), caption, outgoing)
        };
        match sent.await {
            Ok(message) => Ok(Some(message)),
            Err(error) if error.is_entity_text_invalid() || error.is_profile_button_rejected() => {
                Err(error.into())
            }
            Err(error) => {
                tracing::warn!("Failed to deliver a media banner: {error}");
                Ok(None)
            }
        }
    }

    fn lock_ids(&self) -> std::sync::MutexGuard<'_, LruCache<String, BannerRef>> {
        self.banner_ids
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
