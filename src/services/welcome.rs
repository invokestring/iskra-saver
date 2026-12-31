use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use lru::LruCache;
use paperplane::types::{ChatId, InlineKeyboardMarkup, InputFile, PhotoSize, User, UserId};
use paperplane::{Bot, Html};

use crate::error::Result;
use crate::render::banner::AVATAR_SOURCE_PIXELS;
use crate::services::banners::Banners;
use crate::telegram::delivery::largest_file_id;
use crate::telegram::files;
use crate::ui::format;

const CACHE_TTL: Duration = Duration::from_secs(3_600);
const CACHE_LIMIT: NonZeroUsize = NonZeroUsize::new(2_000).expect("non-zero cache size");
const MAX_AVATAR_BYTES: u64 = 5 * 1024 * 1024;
const FILE_NAME: &str = "welcome.png";

struct CachedWelcome {
    created_at: Instant,
    nickname: String,
    file_id: String,
}

fn nickname_of(user: &User) -> String {
    user.username
        .clone()
        .unwrap_or_else(|| format::user_full_name(user))
}

fn avatar_size(sizes: &[PhotoSize]) -> Option<&PhotoSize> {
    let fitting = sizes
        .iter()
        .filter(|size| size.width >= i64::from(AVATAR_SOURCE_PIXELS))
        .min_by_key(|size| size.width);
    fitting.or_else(|| sizes.iter().max_by_key(|size| size.width))
}

pub struct PersonalWelcome {
    bot: Bot,
    banners: Arc<Banners>,
    cache: Mutex<LruCache<i64, CachedWelcome>>,
}

impl PersonalWelcome {
    pub fn new(bot: Bot, banners: Arc<Banners>) -> Self {
        Self {
            bot,
            banners,
            cache: Mutex::new(LruCache::new(CACHE_LIMIT)),
        }
    }

    fn cache(&self) -> MutexGuard<'_, LruCache<i64, CachedWelcome>> {
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn forget_user(&self, owner: i64) {
        self.cache().pop(&owner);
    }

    fn cached_file_id(&self, user_id: i64, nickname: &str) -> Option<String> {
        let mut cache = self.cache();
        let cached = cache.get(&user_id)?;
        (cached.nickname == nickname && cached.created_at.elapsed() <= CACHE_TTL)
            .then(|| cached.file_id.clone())
    }

    async fn avatar(&self, user_id: UserId) -> Option<Vec<u8>> {
        let photos = match self.bot.get_user_profile_photos(user_id).limit(1).await {
            Ok(photos) => photos,
            Err(error) => {
                tracing::warn!("Could not list a profile photo: {error}");
                return None;
            }
        };
        let size = avatar_size(photos.photos.first()?)?;
        match files::download(&self.bot, &size.file_id, size.file_size, MAX_AVATAR_BYTES).await {
            Ok(downloaded) => Some(downloaded.payload),
            Err(error) => {
                tracing::warn!("Could not download a profile photo: {error}");
                None
            }
        }
    }

    async fn photo_for(&self, user: &User, nickname: &str) -> Result<Option<InputFile>> {
        if let Some(file_id) = self.cached_file_id(user.id.0, nickname) {
            return Ok(Some(InputFile::file_id(file_id)));
        }
        let avatar = self.avatar(user.id).await;
        let rendered = self
            .banners
            .render_welcome(avatar, nickname.to_owned())
            .await?;
        Ok(rendered.map(|png| InputFile::bytes(FILE_NAME, png)))
    }

    pub async fn send(
        &self,
        chat_id: i64,
        user: &User,
        text: &str,
        markup: InlineKeyboardMarkup,
    ) -> Result<bool> {
        let nickname = nickname_of(user);
        let Some(photo) = self.photo_for(user, &nickname).await? else {
            return Ok(false);
        };
        let sent = self
            .bot
            .send_photo(ChatId(chat_id), photo)
            .caption(Html(text.to_owned()))
            .reply_markup(markup)
            .await;
        let message = match sent {
            Ok(message) => message,
            Err(error) => {
                tracing::warn!("Failed to send personal welcome banner: {error}");
                return Ok(false);
            }
        };
        if let Some(file_id) = largest_file_id(&message) {
            self.cache().put(
                user.id.0,
                CachedWelcome {
                    created_at: Instant::now(),
                    nickname,
                    file_id,
                },
            );
        }
        Ok(true)
    }
}
