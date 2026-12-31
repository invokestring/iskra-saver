use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use paperplane::Bot;

use crate::config::Paths;
use crate::error::Result;
use crate::models::media::MediaBanner;
use crate::render::banner::{BannerRenderer, Identity, ScreenText};
use crate::render::media::{MediaRenderer, normalize_extension};
use crate::render::pool::RenderPool;
use crate::render::{Ffmpeg, decode_image};
use crate::state::snapshot::ContentKind;
use crate::telegram::files::{self, Downloaded};
use crate::util::fs::{WorkDir, write_atomically};
use crate::util::limits::WindowLimiter;

const MAX_SOURCE_BYTES: u64 = 12 * 1024 * 1024;
const RATE_LIMIT_PER_WINDOW: u32 = 20;
const RATE_WINDOW: Duration = Duration::from_secs(60);
const RATE_KEY_LIMIT: usize = 2_000;
const WORK_DIRECTORY: &str = "tmp";

const WELCOME: ScreenText<'static> = ScreenText {
    title: "Iskra Saver",
    emoji: "👋",
    subtitle: "Правки и удаления сообщений в Telegram",
};

const SCREENS: [(&str, ScreenText<'static>); 3] = [
    ("start.png", WELCOME),
    (
        "admin.png",
        ScreenText {
            title: "Админ-панель",
            emoji: "⌨️",
            subtitle: "Пользователи, блокировки и рассылки",
        },
    ),
    (
        "modules.png",
        ScreenText {
            title: "Модули",
            emoji: "🖼",
            subtitle: "Автоответы, часы в имени и другие настройки",
        },
    ),
];

pub fn is_banner_kind(kind: ContentKind) -> bool {
    matches!(
        kind,
        ContentKind::Photo | ContentKind::Animation | ContentKind::Sticker | ContentKind::VideoNote
    )
}

struct Rendering {
    renderer: Arc<BannerRenderer>,
    media: MediaRenderer,
}

pub struct Banners {
    bot: Bot,
    pool: RenderPool,
    directory: PathBuf,
    work_root: PathBuf,
    rendering: Option<Rendering>,
    rate: WindowLimiter<i64>,
}

impl Banners {
    pub fn new(bot: Bot, paths: &Paths) -> Self {
        let pool = RenderPool::new();
        let directory = paths.rendered_banner_dir();
        let rendering = BannerRenderer::load(&paths.banner_assets_dir())
            .map(Arc::new)
            .map(|renderer| Rendering {
                media: MediaRenderer::new(
                    Arc::clone(&renderer),
                    Ffmpeg::locate(&paths.tools_dir),
                    pool.clone(),
                    directory.clone(),
                ),
                renderer,
            });
        let work_root = std::env::var_os("RUNTIME_DIRECTORY")
            .filter(|root| !root.is_empty())
            .map(|root| PathBuf::from(root).join("iskra-media"))
            .unwrap_or_else(|| directory.join(WORK_DIRECTORY));
        Self {
            bot,
            pool,
            directory,
            work_root,
            rendering,
            rate: WindowLimiter::new(RATE_LIMIT_PER_WINDOW, RATE_WINDOW, RATE_KEY_LIMIT),
        }
    }

    pub async fn prepare(&self) -> Result<()> {
        let legacy = self.directory.join(WORK_DIRECTORY);
        if tokio::fs::try_exists(&legacy).await? {
            tokio::fs::remove_dir_all(legacy).await?;
        }
        let Some(rendering) = &self.rendering else {
            tracing::info!("Banner assets are missing, screens stay text-only");
            return Ok(());
        };
        self.generate_screens(&rendering.renderer).await;
        rendering.media.refresh_plates().await?;
        Ok(())
    }

    async fn generate_screens(&self, renderer: &Arc<BannerRenderer>) {
        let mut rendered = 0;
        for (file_name, text) in SCREENS {
            let renderer = Arc::clone(renderer);
            let identity = Identity {
                avatar: None,
                name: None,
            };
            let outcome = match self
                .pool
                .run(move || renderer.render_screen(&text, &identity))
                .await
            {
                Ok(Ok(payload)) => {
                    write_atomically(&self.directory.join(file_name), &payload).await
                }
                Ok(Err(error)) | Err(error) => Err(error),
            };
            match outcome {
                Ok(()) => rendered += 1,
                Err(error) => tracing::warn!("Failed to render banner {file_name}: {error}"),
            }
        }
        tracing::info!("Screen banners rendered: {rendered}/{}", SCREENS.len());
    }

    pub async fn render_welcome(
        &self,
        avatar: Option<Vec<u8>>,
        name: String,
    ) -> Result<Option<Vec<u8>>> {
        let Some(rendering) = &self.rendering else {
            return Ok(None);
        };
        let renderer = Arc::clone(&rendering.renderer);
        let payload = self
            .pool
            .run(move || {
                let avatar = avatar.as_deref().and_then(decode_image);
                renderer.render_screen(
                    &WELCOME,
                    &Identity {
                        avatar: avatar.as_ref(),
                        name: Some(&name),
                    },
                )
            })
            .await??;
        Ok(Some(payload))
    }

    pub async fn build(
        &self,
        chat_id: i64,
        file_id: &str,
        kind: ContentKind,
    ) -> Option<MediaBanner> {
        if !is_banner_kind(kind) {
            return None;
        }
        let rendering = self.rendering.as_ref()?;
        if !self.rate.allow(chat_id) {
            tracing::debug!("Banner rate limit reached for chat {chat_id}, sending media as is");
            return None;
        }
        let work_dir = match WorkDir::create(&self.work_root, "media").await {
            Ok(work_dir) => work_dir,
            Err(error) => {
                tracing::warn!("Banner work directory could not be created: {error}");
                return None;
            }
        };
        let outcome = self.render_media(rendering, file_id, work_dir.path()).await;
        work_dir.remove().await;
        outcome.unwrap_or_else(|error| {
            tracing::warn!("Failed to build a media banner: {error}");
            None
        })
    }

    async fn render_media(
        &self,
        rendering: &Rendering,
        file_id: &str,
        work_dir: &Path,
    ) -> Result<Option<MediaBanner>> {
        let Some((source, extension)) = self.fetch(file_id, work_dir).await? else {
            return Ok(None);
        };
        if !rendering.media.supports(&extension) {
            return Ok(None);
        }
        rendering.media.render(&source, &extension, work_dir).await
    }

    async fn fetch(&self, file_id: &str, work_dir: &Path) -> Result<Option<(PathBuf, String)>> {
        let Downloaded {
            remote_path,
            payload,
        } = match files::download(&self.bot, file_id, None, MAX_SOURCE_BYTES).await {
            Ok(downloaded) => downloaded,
            Err(files::DownloadError::TooLarge { limit }) => {
                tracing::debug!("Media is larger than {limit} bytes, too large for a banner");
                return Ok(None);
            }
            Err(files::DownloadError::Failed(error)) => return Err(error),
        };
        if payload.is_empty() {
            return Ok(None);
        }
        let extension = normalize_extension(&remote_path);
        let suffix = if extension.is_empty() {
            "bin"
        } else {
            &extension
        };
        let target = work_dir.join(format!("source.{suffix}"));
        tokio::fs::write(&target, payload).await?;
        Ok(Some((target, extension)))
    }
}
