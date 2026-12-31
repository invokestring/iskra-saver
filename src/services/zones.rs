use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, PoisonError};

use lru::LruCache;
use tokio::sync::OnceCell;

use crate::db::Database;
use crate::error::Result;
use crate::ui::format::{self, TimeStyle};
use crate::ui::texts;
use crate::util::time::Timestamp;
use crate::util::zone::Zone;

const CACHE_LIMIT: NonZeroUsize = NonZeroUsize::new(20_000).expect("non-zero cache size");

type ZoneCache = LruCache<i64, Arc<OnceCell<Zone>>>;

pub struct OwnerZones {
    db: Arc<Database>,
    zones: Mutex<ZoneCache>,
}

impl OwnerZones {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            zones: Mutex::new(LruCache::new(CACHE_LIMIT)),
        }
    }

    pub async fn zone_of(&self, owner_user_id: Option<i64>) -> Zone {
        let Some(owner) = owner_user_id else {
            return Zone::Server;
        };
        let cell = Arc::clone(self.lock().get_or_insert(owner, Arc::default));
        match cell.get_or_try_init(|| self.load(owner)).await {
            Ok(zone) => *zone,
            Err(error) => {
                tracing::warn!("Could not load the timezone of owner {owner}: {error}");
                Zone::Server
            }
        }
    }

    pub fn forget_user(&self, owner: i64) {
        self.lock().pop(&owner);
    }

    pub fn set(&self, owner_user_id: i64, zone: Zone) {
        self.lock()
            .put(owner_user_id, Arc::new(OnceCell::new_with(Some(zone))));
    }

    pub async fn short_date(&self, value: Option<Timestamp>, owner_user_id: Option<i64>) -> String {
        format::short_date(value, self.zone_of(owner_user_id).await)
    }

    pub async fn time_html(
        &self,
        value: Option<Timestamp>,
        owner_user_id: Option<i64>,
        style: TimeStyle,
    ) -> String {
        format::time_html(value, self.zone_of(owner_user_id).await, style)
    }

    pub async fn date_line(&self, value: Option<Timestamp>, owner_user_id: Option<i64>) -> String {
        let moment = self
            .time_html(value, owner_user_id, TimeStyle::DateTime)
            .await;
        format!("{} Дата: <b>{moment}</b>", texts::EMOJI_DATE)
    }

    async fn load(&self, owner: i64) -> Result<Zone> {
        let timezone_id = self
            .db
            .timers
            .get(owner)
            .await?
            .and_then(|settings| settings.timezone_id);
        let Some(timezone_id) = timezone_id else {
            return Ok(Zone::Server);
        };
        Ok(Zone::parse(&timezone_id).unwrap_or_else(|| {
            tracing::warn!("Owner {owner} has an unusable timezone");
            Zone::Server
        }))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ZoneCache> {
        self.zones.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
