use std::sync::Arc;
use std::time::Duration;

use super::tasks::run_periodically;
use crate::config::RETENTION_SWEEP_INTERVAL;
use crate::db::{Database, RetentionCutoffs};
use crate::error::Result;
use crate::util::time::Timestamp;

const INITIAL_DELAY: Duration = Duration::from_secs(60);

pub async fn sweep_forever(db: Arc<Database>) -> Result<()> {
    run_periodically(
        "retention-sweeper",
        RETENTION_SWEEP_INTERVAL,
        INITIAL_DELAY,
        || sweep(&db),
    )
    .await
}

async fn sweep(db: &Database) -> Result<()> {
    let removed = db
        .maintenance
        .purge(&RetentionCutoffs::at(Timestamp::now()))
        .await?;
    if removed > 0 {
        tracing::info!("Retention sweep removed {removed} expired records");
    }
    Ok(())
}
