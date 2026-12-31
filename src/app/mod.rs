pub mod core;
pub mod features;
mod privacy;
pub mod run;
#[cfg(test)]
pub(crate) mod tests;

use std::sync::Arc;

pub use self::core::Core;
pub use self::features::Features;

#[derive(Clone)]
pub struct App {
    pub core: Arc<Core>,
    pub features: Arc<Features>,
}

impl App {
    pub fn new(core: Arc<Core>, features: Arc<Features>) -> Self {
        Self { core, features }
    }

    pub fn start_background(&self) {
        let app = self.clone();
        self.core.tasks.spawn("startup-restore", async move {
            app.restore().await;
            Ok(())
        });
        let core = &self.core;
        let reachability = Arc::clone(&core.reachability);
        let bot = core.bot.clone();
        core.tasks.spawn("startup-block-states", async move {
            reachability.audit_unknown(&bot).await
        });
        let messages = Arc::clone(&core.messages);
        core.tasks.ensure("expire-message-cache", async move {
            let minute = crate::util::time::minutes(1);
            crate::runtime::tasks::run_periodically("expire-message-cache", minute, minute, || {
                messages.purge_expired();
                std::future::ready(Ok(()))
            })
            .await
        });
        let db = Arc::clone(&core.db);
        core.tasks.ensure(
            "retention-sweeper",
            crate::runtime::retention::sweep_forever(db),
        );
    }

    async fn restore(&self) {
        let (core, features) = (&self.core, &self.features);
        tokio::join!(
            async {
                core.business.restore_saved().await;
                report_restore("timers", features.timer.restore().await);
            },
            async { report_restore("banners", features.banners.prepare().await) },
            async { report_restore("sticker cleaner", features.cleaner.restore().await) },
            async {
                report_restore("card targets", features.cards.restore().await);
                report_restore("account sessions", features.account.restore().await);
            },
        );
    }

    pub async fn shutdown(&self) {
        self.core.tasks.close(crate::config::SHUTDOWN_GRACE).await;
        self.features.cleaner.stop();
        self.features.account.stop_all();
    }
}

fn report_restore(step: &str, outcome: crate::error::Result<()>) {
    if let Err(error) = outcome {
        tracing::error!("Restoring {step} on startup failed: {error}");
    }
}
