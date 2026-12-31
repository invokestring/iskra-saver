use std::sync::Arc;

use tokio::sync::Semaphore;

use crate::error::{Error, Result};

const MAX_RENDER_THREADS: usize = 4;

#[derive(Clone)]
pub struct RenderPool {
    permits: Arc<Semaphore>,
    threads: u32,
}

impl RenderPool {
    pub fn new() -> Self {
        let cores = std::thread::available_parallelism().map_or(2, usize::from);
        let threads = cores.saturating_sub(1).clamp(1, MAX_RENDER_THREADS);
        Self {
            permits: Arc::new(Semaphore::new(threads)),
            threads: threads as u32,
        }
    }

    pub fn threads(&self) -> usize {
        self.threads as usize
    }

    pub async fn run<T: Send + 'static>(
        &self,
        job: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T> {
        self.run_wide(1, job).await
    }

    pub async fn run_wide<T: Send + 'static>(
        &self,
        width: u32,
        job: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T> {
        let _permits = self
            .permits
            .acquire_many(width.clamp(1, self.threads))
            .await
            .map_err(|_| Error::invalid("render pool is closed"))?;
        tokio::task::spawn_blocking(job)
            .await
            .map_err(|error| Error::invalid(format!("render job failed: {error}")))
    }
}

impl Default for RenderPool {
    fn default() -> Self {
        Self::new()
    }
}
