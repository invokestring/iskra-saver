use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::OnceCell;

use crate::db::Database;
use crate::error::Result;

const BOT_ENABLED_KEY: &str = "bot_enabled";

struct CachedFlag {
    key: &'static str,
    default: bool,
    value: OnceCell<AtomicBool>,
}

impl CachedFlag {
    const fn new(key: &'static str, default: bool) -> Self {
        Self {
            key,
            default,
            value: OnceCell::const_new(),
        }
    }

    async fn cell(&self, db: &Database) -> Result<&AtomicBool> {
        self.value
            .get_or_try_init(|| async {
                db.settings
                    .flag(self.key, self.default)
                    .await
                    .map(AtomicBool::new)
            })
            .await
    }

    async fn get(&self, db: &Database) -> Result<bool> {
        Ok(self.cell(db).await?.load(Ordering::Relaxed))
    }

    async fn set(&self, db: &Database, value: bool) -> Result<()> {
        db.settings.set_flag(self.key, value).await?;
        self.cell(db).await?.store(value, Ordering::Relaxed);
        Ok(())
    }
}

pub struct BotFlags {
    db: Arc<Database>,
    bot_enabled: CachedFlag,
}

impl BotFlags {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            bot_enabled: CachedFlag::new(BOT_ENABLED_KEY, true),
        }
    }

    pub async fn is_bot_enabled(&self) -> Result<bool> {
        self.bot_enabled.get(&self.db).await
    }

    pub async fn set_bot_enabled(&self, enabled: bool) -> Result<()> {
        self.bot_enabled.set(&self.db, enabled).await
    }
}
