use std::path::{Path, PathBuf};

use crate::config::Paths;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScreenMedia {
    Start,
    Timer,
    RequiredSubscription,
    Instruction,
    Features,
    AutoResponder,
    Admin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Photo,
    Animation,
    Video,
}

impl ScreenMedia {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Timer => "timer",
            Self::RequiredSubscription => "required_subscription",
            Self::Instruction => "instruction",
            Self::Features => "features",
            Self::AutoResponder => "auto_responder",
            Self::Admin => "admin",
        }
    }

    pub const fn file_name(self) -> &'static str {
        match self {
            Self::Start => "start.png",
            Self::Timer => "timer.mp4",
            Self::RequiredSubscription => "needsubscribe.mp4",
            Self::Instruction => "instruction.mp4",
            Self::Features => "modules.png",
            Self::AutoResponder => "autoanswer.mp4",
            Self::Admin => "admin.png",
        }
    }

    pub fn setting_key(self) -> String {
        format!("screen_media_file_id:{}", self.key())
    }

    pub async fn resolve(self, paths: &Paths) -> std::io::Result<Option<PathBuf>> {
        let candidates = [
            paths.rendered_banner_dir().join(self.file_name()),
            paths.assets_dir.join(self.file_name()),
        ];
        let fallback = (self == Self::RequiredSubscription).then(|| paths.subscription_gif());
        for candidate in candidates.into_iter().chain(fallback) {
            match tokio::fs::metadata(&candidate).await {
                Ok(metadata) if metadata.is_file() => return Ok(Some(candidate)),
                Ok(_) => continue,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            }
        }
        Ok(None)
    }
}

impl MediaKind {
    pub fn of(path: &Path) -> Self {
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .map(str::to_ascii_lowercase);
        match extension.as_deref() {
            Some("png" | "jpg" | "jpeg") => Self::Photo,
            Some("gif") => Self::Animation,
            _ => Self::Video,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_media_kind_by_extension() {
        assert_eq!(MediaKind::of(Path::new("a/start.PNG")), MediaKind::Photo);
        assert_eq!(
            MediaKind::of(Path::new("subscribe.gif")),
            MediaKind::Animation
        );
        assert_eq!(MediaKind::of(Path::new("timer.mp4")), MediaKind::Video);
    }
}
