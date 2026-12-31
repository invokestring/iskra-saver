use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use tokio::task::{AbortHandle, Id};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::error::Result;

struct NamedTask {
    supervisor: Weak<TaskSupervisor>,
    name: String,
    id: Id,
}

impl Drop for NamedTask {
    fn drop(&mut self) {
        let Some(supervisor) = self.supervisor.upgrade() else {
            return;
        };
        let mut named = supervisor.lock_named();
        if named
            .get(&self.name)
            .is_some_and(|handle| handle.id() == self.id)
        {
            named.remove(&self.name);
        }
    }
}

pub struct TaskSupervisor {
    tracker: TaskTracker,
    shutdown: CancellationToken,
    named: Mutex<HashMap<String, AbortHandle>>,
}

impl TaskSupervisor {
    pub fn new() -> Self {
        Self {
            tracker: TaskTracker::new(),
            shutdown: CancellationToken::new(),
            named: Mutex::default(),
        }
    }

    pub fn is_closed(&self) -> bool {
        self.shutdown.is_cancelled()
    }

    pub fn spawn<F>(&self, name: &str, task: F)
    where
        F: Future<Output = Result<()>> + Send + 'static,
    {
        if self.is_closed() {
            return;
        }
        let shutdown = self.shutdown.clone();
        let name = name.to_owned();
        self.tracker.spawn(async move {
            Self::guarded(shutdown, &name, task).await;
        });
    }

    pub fn ensure<F>(self: &Arc<Self>, name: &str, task: F)
    where
        F: Future<Output = Result<()>> + Send + 'static,
    {
        self.start_named(name, task, false);
    }

    pub fn replace<F>(self: &Arc<Self>, name: &str, task: F)
    where
        F: Future<Output = Result<()>> + Send + 'static,
    {
        self.start_named(name, task, true);
    }

    pub fn is_running(&self, name: &str) -> bool {
        self.lock_named()
            .get(name)
            .is_some_and(|handle| !handle.is_finished())
    }

    pub fn cancel(&self, name: &str) -> bool {
        self.lock_named()
            .remove(name)
            .map(|handle| handle.abort())
            .is_some()
    }

    pub fn running_with_prefix(&self, prefix: &str) -> usize {
        self.lock_named()
            .iter()
            .filter(|(name, handle)| name.starts_with(prefix) && !handle.is_finished())
            .count()
    }

    pub fn cancel_prefix(&self, prefix: &str) {
        self.lock_named().retain(|name, handle| {
            let matched = name.starts_with(prefix);
            if matched {
                handle.abort();
            }
            !matched
        });
    }

    pub async fn close(&self, grace: Duration) {
        self.shutdown.cancel();
        self.tracker.close();
        if tokio::time::timeout(grace, self.tracker.wait())
            .await
            .is_err()
        {
            tracing::warn!("Background tasks did not stop within {grace:?}, aborting them");
            for (_, handle) in self.lock_named().drain() {
                handle.abort();
            }
        }
    }

    fn start_named<F>(self: &Arc<Self>, name: &str, task: F, replace: bool)
    where
        F: Future<Output = Result<()>> + Send + 'static,
    {
        if self.is_closed() {
            return;
        }
        let mut named = self.lock_named();
        if let Some(previous) = named.get(name).filter(|handle| !handle.is_finished()) {
            if !replace {
                return;
            }
            previous.abort();
        }
        let supervisor = Arc::downgrade(self);
        let shutdown = self.shutdown.clone();
        let key = name.to_owned();
        let handle = self.tracker.spawn(async move {
            let registration = NamedTask {
                supervisor,
                name: key,
                id: tokio::task::id(),
            };
            Self::guarded(shutdown, &registration.name, task).await;
        });
        named.insert(name.to_owned(), handle.abort_handle());
    }

    async fn guarded(
        shutdown: CancellationToken,
        name: &str,
        task: impl Future<Output = Result<()>>,
    ) {
        tokio::select! {
            () = shutdown.cancelled() => {}
            outcome = task => {
                if let Err(error) = outcome {
                    tracing::error!("Background task {name} failed: {error}");
                }
            }
        }
    }

    fn lock_named(&self) -> std::sync::MutexGuard<'_, HashMap<String, AbortHandle>> {
        self.named
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

pub async fn run_periodically<F, Fut>(
    name: &str,
    interval: Duration,
    initial_delay: Duration,
    mut step: F,
) -> Result<()>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<()>>,
{
    tokio::time::sleep(initial_delay).await;
    let mut ticker = tokio::time::interval(interval);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        ticker.tick().await;
        if let Err(error) = step().await {
            tracing::error!("Periodic task {name} failed, retrying in {interval:?}: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::pending;
    use tokio::sync::oneshot;

    #[tokio::test]
    async fn completed_tasks_leave_the_registry_without_another_spawn() {
        let tasks = Arc::new(TaskSupervisor::new());
        tasks.ensure("once", async { Ok(()) });
        tasks.tracker.close();
        tasks.tracker.wait().await;
        assert!(tasks.lock_named().is_empty());
    }

    #[tokio::test]
    async fn replacing_a_running_task_keeps_the_new_registration() {
        let tasks = Arc::new(TaskSupervisor::new());
        let (ready, started) = oneshot::channel();
        let (done, cancelled) = oneshot::channel::<()>();
        tasks.ensure("worker", async move {
            ready.send(()).unwrap();
            let _done = done;
            pending().await
        });
        started.await.unwrap();
        tasks.replace("worker", pending());
        assert!(cancelled.await.is_err());
        let id = tasks.lock_named()["worker"].id();
        tasks.ensure("worker", pending());
        assert_eq!(tasks.lock_named()["worker"].id(), id);
        assert!(tasks.is_running("worker"));
        assert!(tasks.cancel("worker"));
        tasks.close(Duration::from_secs(1)).await;
        assert!(tasks.lock_named().is_empty());
    }
}
