use paperplane::types::{Message, MessageEntity};

use crate::state::snapshot::{ContentKind, UNKNOWN_CONTENT};
use crate::telegram::photos;
use crate::ui::format;
use crate::util::html;

pub const PHOTO_ICON: &str = "<tg-emoji emoji-id=\"5382205393302756700\">🖼</tg-emoji>";
const VIDEO_ICON: &str = "<tg-emoji emoji-id=\"5445408306669582934\">▶️</tg-emoji>";
const VOICE_ICON: &str = "<tg-emoji emoji-id=\"5445030469806618301\">🔊</tg-emoji>";
const ROUND_ICON: &str = "<tg-emoji emoji-id=\"6035128606563241721\">🖼</tg-emoji>";
const AUDIO_ICON: &str = "<tg-emoji emoji-id=\"5384277294116284331\">🎵</tg-emoji>";
const DOCUMENT_ICON: &str = "<tg-emoji emoji-id=\"5444924349754667822\">💼</tg-emoji>";
pub const STICKER_ICON: &str = "<tg-emoji emoji-id=\"5814690801665446789\">🎨</tg-emoji>";
const CONTACT_ICON: &str = "<tg-emoji emoji-id=\"5870994129244131212\">👤</tg-emoji>";
const LOCATION_ICON: &str = "<tg-emoji emoji-id=\"5445326466067754897\">🌐</tg-emoji>";
const POLL_ICON: &str = "<tg-emoji emoji-id=\"5447460764166158313\">🔖</tg-emoji>";
const UNNAMED_DOCUMENT: &str = "без имени";

#[derive(Debug, Default)]
pub struct Content {
    pub kind: ContentKind,
    pub description: String,
    pub file_id: Option<String>,
    pub file_name: Option<String>,
    pub text: Option<String>,
    pub text_entities: Vec<MessageEntity>,
    pub sticker_emoji: Option<String>,
    pub sticker_set_name: Option<String>,
}

impl Content {
    fn new(kind: ContentKind, description: String) -> Self {
        Self {
            kind,
            description,
            ..Self::default()
        }
    }

    fn unknown() -> Self {
        Self::new(ContentKind::Unknown, UNKNOWN_CONTENT.to_owned())
    }

    fn with_file(mut self, file_id: &str, file_name: Option<&String>) -> Self {
        self.file_id = Some(file_id.to_owned());
        self.file_name = file_name.cloned();
        self
    }
}

pub fn describe(message: &Message, prefix: &str) -> Content {
    photo(message, prefix)
        .or_else(|| video(message, prefix))
        .or_else(|| voice(message, prefix))
        .or_else(|| video_note(message, prefix))
        .or_else(|| audio(message, prefix))
        .or_else(|| animation(message, prefix))
        .or_else(|| sticker(message, prefix))
        .or_else(|| document(message, prefix))
        .or_else(|| contact(message, prefix))
        .or_else(|| location(message, prefix))
        .or_else(|| poll(message, prefix))
        .or_else(|| text(message))
        .unwrap_or_else(Content::unknown)
}

fn bytes(value: Option<i64>) -> String {
    format::size(value.and_then(|value| u64::try_from(value).ok()))
}

fn seconds(value: i64) -> String {
    format::duration(u64::try_from(value).ok())
}

fn line(parts: &[&str]) -> String {
    format::join_non_empty(parts.iter().copied())
}

fn captioned(parts: &[&str], message: &Message) -> String {
    let base = line(parts);
    match message
        .caption
        .as_deref()
        .filter(|caption| !caption.is_empty())
    {
        Some(caption) => format!("{base}\nПодпись: {}", html::quote(caption)),
        None => base,
    }
}

fn optional(value: Option<&String>) -> &str {
    value.map_or("", String::as_str)
}

fn photo(message: &Message, prefix: &str) -> Option<Content> {
    let best = photos::largest(&message.photo)?;
    let head = format!("{prefix}{PHOTO_ICON} Фото | {}x{}", best.width, best.height);
    let description = captioned(&[&head, &bytes(best.file_size)], message);
    Some(Content::new(ContentKind::Photo, description).with_file(&best.file_id, None))
}

fn video(message: &Message, prefix: &str) -> Option<Content> {
    let video = message.video.as_ref()?;
    let head = format!(
        "{prefix}{VIDEO_ICON} Видео | {}x{}",
        video.width, video.height
    );
    let parts = [
        head.as_str(),
        &seconds(video.duration),
        &bytes(video.file_size),
        optional(video.file_name.as_ref()),
    ];
    let description = captioned(&parts, message);
    Some(
        Content::new(ContentKind::Video, description)
            .with_file(&video.file_id, video.file_name.as_ref()),
    )
}

fn voice(message: &Message, prefix: &str) -> Option<Content> {
    let voice = message.voice.as_ref()?;
    let head = format!("{prefix}{VOICE_ICON} Голосовое");
    let description = captioned(
        &[&head, &seconds(voice.duration), &bytes(voice.file_size)],
        message,
    );
    Some(Content::new(ContentKind::Voice, description).with_file(&voice.file_id, None))
}

fn video_note(message: &Message, prefix: &str) -> Option<Content> {
    let note = message.video_note.as_ref()?;
    let head = format!("{prefix}{ROUND_ICON} Видеосообщение");
    let description = line(&[&head, &seconds(note.duration), &bytes(note.file_size)]);
    Some(Content::new(ContentKind::VideoNote, description).with_file(&note.file_id, None))
}

fn audio(message: &Message, prefix: &str) -> Option<Content> {
    let audio = message.audio.as_ref()?;
    let head = format!("{prefix}{AUDIO_ICON} Аудио");
    let parts = [
        head.as_str(),
        optional(audio.performer.as_ref()),
        optional(audio.title.as_ref()),
        &seconds(audio.duration),
        &bytes(audio.file_size),
    ];
    let description = captioned(&parts, message);
    Some(
        Content::new(ContentKind::Audio, description)
            .with_file(&audio.file_id, audio.file_name.as_ref()),
    )
}

fn animation(message: &Message, prefix: &str) -> Option<Content> {
    let animation = message.animation.as_ref()?;
    let head = format!(
        "{prefix}{ROUND_ICON} GIF | {}x{}",
        animation.width, animation.height
    );
    let parts = [
        head.as_str(),
        &seconds(animation.duration),
        &bytes(animation.file_size),
        optional(animation.file_name.as_ref()),
    ];
    let description = captioned(&parts, message);
    Some(
        Content::new(ContentKind::Animation, description)
            .with_file(&animation.file_id, animation.file_name.as_ref()),
    )
}

fn sticker(message: &Message, prefix: &str) -> Option<Content> {
    let sticker = message.sticker.as_ref()?;
    let head = format!("{prefix}{STICKER_ICON} Стикер");
    let set = sticker
        .set_name
        .as_ref()
        .map(|name| format!("пак: {name}"))
        .unwrap_or_default();
    let description = line(&[&head, optional(sticker.emoji.as_ref()), &set]);
    let mut content =
        Content::new(ContentKind::Sticker, description).with_file(&sticker.file_id, None);
    content.sticker_emoji = sticker.emoji.clone();
    content.sticker_set_name = sticker.set_name.clone();
    Some(content)
}

fn document(message: &Message, prefix: &str) -> Option<Content> {
    let document = message.document.as_ref()?;
    let name = document
        .file_name
        .as_deref()
        .filter(|name| !name.is_empty())
        .unwrap_or(UNNAMED_DOCUMENT);
    let head = format!("{prefix}{DOCUMENT_ICON} Документ | {name}");
    let description = captioned(&[&head, &bytes(document.file_size)], message);
    Some(
        Content::new(ContentKind::Document, description)
            .with_file(&document.file_id, document.file_name.as_ref()),
    )
}

fn contact(message: &Message, prefix: &str) -> Option<Content> {
    let contact = message.contact.as_ref()?;
    let name = format::joined_name(&contact.first_name, contact.last_name.as_deref());
    let description = format!(
        "{prefix}{CONTACT_ICON} Контакт | {}",
        html::quote(name.trim())
    );
    Some(Content::new(ContentKind::Contact, description))
}

fn location(message: &Message, prefix: &str) -> Option<Content> {
    let location = message.location.as_ref()?;
    let description = format!(
        "{prefix}{LOCATION_ICON} Геолокация | {:.5}, {:.5}",
        location.latitude, location.longitude
    );
    Some(Content::new(ContentKind::Location, description))
}

fn poll(message: &Message, prefix: &str) -> Option<Content> {
    let poll = message.poll.as_ref()?;
    let description = format!(
        "{prefix}{POLL_ICON} Опрос | {}",
        html::quote(&poll.question)
    );
    Some(Content::new(ContentKind::Poll, description))
}

fn text(message: &Message) -> Option<Content> {
    let text = message.text.as_ref().filter(|text| !text.is_empty())?;
    Some(Content {
        kind: ContentKind::Text,
        text: Some(text.clone()),
        text_entities: message.entities.clone(),
        ..Content::default()
    })
}
