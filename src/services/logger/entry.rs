use crate::state::snapshot::{ContentKind, MessageSnapshot};

#[derive(Debug, Clone)]
pub struct LogMedia {
    pub kind: ContentKind,
    pub file_id: String,
}

impl LogMedia {
    pub fn of_snapshot(snapshot: &MessageSnapshot) -> Option<Self> {
        let file_id = snapshot.file_id.clone()?;
        snapshot.content.is_log_media().then_some(Self {
            kind: snapshot.content,
            file_id,
        })
    }

    pub fn savable_of(snapshot: &MessageSnapshot) -> Option<Self> {
        let file_id = snapshot.file_id.clone()?;
        snapshot.content.is_savable_media().then_some(Self {
            kind: snapshot.content,
            file_id,
        })
    }
}

#[derive(Debug, Clone)]
pub enum LogEntry {
    Text(String),
    Media { text: String, media: LogMedia },
    Rich { text: String, rich_html: String },
}

impl LogEntry {
    pub fn with_optional_media(text: String, media: Option<LogMedia>) -> Self {
        match media {
            Some(media) => Self::Media { text, media },
            None => Self::Text(text),
        }
    }
}
