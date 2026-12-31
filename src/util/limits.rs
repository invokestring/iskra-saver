use std::collections::HashMap;
use std::hash::Hash;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use lru::LruCache;
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};

struct Window {
    started_at: Instant,
    used: u32,
}

pub struct WindowLimiter<K> {
    limit: u32,
    window: Duration,
    windows: Mutex<LruCache<K, Window>>,
}

impl<K: Eq + Hash> WindowLimiter<K> {
    pub fn new(limit: u32, window: Duration, key_limit: usize) -> Self {
        Self {
            limit,
            window,
            windows: Mutex::new(LruCache::new(
                NonZeroUsize::new(key_limit).expect("non-zero window capacity"),
            )),
        }
    }

    pub fn allow(&self, key: K) -> bool {
        let now = Instant::now();
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        let window = windows.get_or_insert_mut(key, || Window {
            started_at: now,
            used: 0,
        });
        if now.duration_since(window.started_at) >= self.window {
            *window = Window {
                started_at: now,
                used: 0,
            };
        }
        if window.used >= self.limit {
            return false;
        }
        window.used += 1;
        true
    }
}

pub struct ExpiringSet<K> {
    ttl: Duration,
    entries: Mutex<LruCache<K, Instant>>,
}

impl<K: Eq + Hash> ExpiringSet<K> {
    pub fn new(ttl: Duration, key_limit: usize) -> Self {
        Self {
            ttl,
            entries: Mutex::new(LruCache::new(
                NonZeroUsize::new(key_limit).expect("non-zero set capacity"),
            )),
        }
    }

    pub fn contains(&self, key: &K) -> bool {
        let entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries
            .peek(key)
            .is_some_and(|stored| stored.elapsed() < self.ttl)
    }

    pub fn insert(&self, key: K) {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.put(key, Instant::now());
    }

    pub fn remove(&self, key: &K) {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop(key);
    }
}

pub struct KeyedLocks<K> {
    locks: Mutex<HashMap<K, Arc<AsyncMutex<()>>>>,
}

pub struct KeyedGuard<'a, K: Eq + Hash + Clone> {
    owner: &'a KeyedLocks<K>,
    key: K,
    guard: Option<OwnedMutexGuard<()>>,
}

impl<K: Eq + Hash + Clone> KeyedLocks<K> {
    pub fn new() -> Self {
        Self {
            locks: Mutex::new(HashMap::new()),
        }
    }

    pub async fn hold(&self, key: K) -> KeyedGuard<'_, K> {
        let lock = Arc::clone(
            self.locks
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(key.clone())
                .or_insert_with(|| Arc::new(AsyncMutex::new(()))),
        );
        let mut guard = KeyedGuard {
            owner: self,
            key,
            guard: None,
        };
        guard.guard = Some(lock.lock_owned().await);
        guard
    }
}

impl<K: Eq + Hash + Clone> Default for KeyedLocks<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Eq + Hash + Clone> Drop for KeyedGuard<'_, K> {
    fn drop(&mut self) {
        drop(self.guard.take());
        let mut locks = self
            .owner
            .locks
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if locks
            .get(&self.key)
            .is_some_and(|lock| Arc::strong_count(lock) == 1)
        {
            locks.remove(&self.key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_limiter_caps_per_key() {
        let limiter = WindowLimiter::new(2, Duration::from_secs(60), 10);
        assert!(limiter.allow(1));
        assert!(limiter.allow(1));
        assert!(!limiter.allow(1));
        assert!(limiter.allow(2));
    }

    #[test]
    fn expiring_set_forgets_only_the_removed_key() {
        let set = ExpiringSet::new(Duration::from_secs(60), 10);
        set.insert(5);
        set.insert(6);
        set.remove(&5);
        assert!(!set.contains(&5));
        assert!(set.contains(&6));
    }

    #[tokio::test]
    async fn keyed_locks_release_entries() {
        let locks = KeyedLocks::new();
        {
            let _guard = locks.hold("a").await;
        }
        assert!(locks.locks.lock().expect("lock").is_empty());
    }

    #[test]
    fn busy_keys_keep_their_budget_at_capacity() {
        let limiter = WindowLimiter::new(2, Duration::from_secs(60), 2);
        assert!(limiter.allow(1));
        assert!(limiter.allow(2));
        assert!(limiter.allow(1));
        assert!(limiter.allow(3));
        assert!(!limiter.allow(1));
        assert_eq!(limiter.windows.lock().unwrap().len(), 2);
    }

    #[test]
    fn full_set_keeps_recent_entries_and_renews_existing_keys() {
        let set = ExpiringSet::new(Duration::from_secs(60), 2);
        set.insert(1);
        set.insert(2);
        set.insert(1);
        assert!(set.contains(&2));
        set.insert(3);
        assert!(set.contains(&1));
        assert!(!set.contains(&2));
        assert!(set.contains(&3));
    }

    #[test]
    fn expired_entries_and_windows_can_be_reused() {
        let set = ExpiringSet::new(Duration::ZERO, 1);
        set.insert(1);
        assert!(!set.contains(&1));
        let limiter = WindowLimiter::new(1, Duration::ZERO, 1);
        assert!(limiter.allow(1));
        assert!(limiter.allow(1));
    }

    #[tokio::test]
    async fn cancelling_the_last_waiter_releases_the_key() {
        let locks = KeyedLocks::new();
        let held = locks.hold("a").await;
        let mut waiting = Box::pin(locks.hold("a"));
        tokio::select! {
            biased;
            _ = &mut waiting => panic!("key already held"),
            _ = std::future::ready(()) => {}
        }
        drop(held);
        drop(waiting);
        assert!(locks.locks.lock().unwrap().is_empty());
    }
}
