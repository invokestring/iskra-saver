use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::Hash;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use lru::LruCache;

use super::snapshot::{ChatKey, ChatPhotoState, MessageKey, MessageSnapshot};
use crate::util::time::{Timestamp, hours};

struct Cached<T> {
    owner: Option<i64>,
    received: Instant,
    value: T,
}

impl<T> Cached<T> {
    fn new(owner: Option<i64>, value: T) -> Self {
        Self {
            owner,
            received: Instant::now(),
            value,
        }
    }

    fn expired(&self, limited: &HashSet<i64>, now: Instant) -> bool {
        now.saturating_duration_since(self.received) >= hours(24)
            && self.owner.is_some_and(|id| limited.contains(&id))
    }

    fn should_remove(&self, owner: Option<i64>, limited: &HashSet<i64>, now: Instant) -> bool {
        match owner {
            Some(id) => self.owner == Some(id),
            None => self.expired(limited, now),
        }
    }
}

struct Inner {
    limited: HashSet<i64>,
    messages: LruCache<MessageKey, Cached<Arc<MessageSnapshot>>>,
    activity: HashMap<ChatKey, BTreeSet<(Timestamp, i64)>>,
    chat_photos: LruCache<ChatKey, Cached<ChatPhotoState>>,
    card_replies: LruCache<(i64, u64), Cached<(Timestamp, String)>>,
    suppressed_deletes: LruCache<MessageKey, ()>,
    prank_messages: LruCache<MessageKey, ()>,
}

impl Inner {
    fn discard(&mut self, key: &MessageKey) {
        if let Some(old) = self.messages.pop(key) {
            self.remove_activity(&key.chat, &old.value);
        }
        self.suppressed_deletes.pop(key);
        self.prank_messages.pop(key);
    }

    fn purge(&mut self, owner: Option<i64>, now: Instant) {
        if owner.is_none() && self.limited.is_empty() {
            return;
        }
        let limited = &self.limited;
        let stale: Vec<_> = self
            .messages
            .iter()
            .filter(|(_, entry)| entry.should_remove(owner, limited, now))
            .map(|(key, _)| key.clone())
            .collect();
        remove_where(&mut self.chat_photos, |_, entry| {
            entry.should_remove(owner, limited, now)
        });
        remove_where(&mut self.card_replies, |_, entry| {
            entry.should_remove(owner, limited, now)
        });
        for key in stale {
            self.discard(&key);
        }
    }

    fn remove_activity(&mut self, chat: &ChatKey, snapshot: &MessageSnapshot) {
        if let Some(entries) = self.activity.get_mut(chat) {
            entries.remove(&(snapshot.date, snapshot.message_id));
            if entries.is_empty() {
                self.activity.remove(chat);
            }
        }
    }
}

pub enum StoreResult {
    Inserted,
    Replaced(Arc<MessageSnapshot>),
    Ignored,
}

pub struct DeletedMessages {
    pub snapshots: Vec<MessageSnapshot>,
    pub cleared_chat_size: Option<usize>,
}

pub struct MessageStore {
    inner: Mutex<Inner>,
}

impl MessageStore {
    pub fn new(capacity: NonZeroUsize, limited: HashSet<i64>) -> Self {
        Self {
            inner: Mutex::new(Inner {
                limited,
                messages: LruCache::new(capacity),
                activity: HashMap::new(),
                chat_photos: LruCache::new(capacity),
                card_replies: LruCache::new(capacity),
                suppressed_deletes: LruCache::new(capacity),
                prank_messages: LruCache::new(capacity),
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn short_retention(&self, owner: i64) -> bool {
        self.lock().limited.contains(&owner)
    }

    pub fn set_short_retention(&self, owner: i64, enabled: bool) {
        let mut inner = self.lock();
        if enabled {
            inner.limited.insert(owner);
        }
        inner.purge(None, Instant::now());
        if !enabled {
            inner.limited.remove(&owner);
        }
    }

    pub fn purge_expired(&self) {
        self.lock().purge(None, Instant::now());
    }

    pub fn clear_owner(&self, owner: i64) {
        self.lock().purge(Some(owner), Instant::now());
    }

    pub fn set_card_reply(&self, owner: i64, target: u64, at: Timestamp, reply: String) {
        self.lock()
            .card_replies
            .put((owner, target), Cached::new(Some(owner), (at, reply)));
    }

    pub fn card_reply(&self, owner: i64, target: u64, at: Timestamp) -> Option<String> {
        let mut inner = self.lock();
        let key = (owner, target);
        let entry = inner.card_replies.peek(&key)?;
        if entry.expired(&inner.limited, Instant::now()) {
            inner.card_replies.pop(&key);
            return None;
        }
        (entry.value.0 == at).then(|| entry.value.1.clone())
    }

    pub fn forget_card_reply(&self, owner: i64, target: u64) {
        self.lock().card_replies.pop(&(owner, target));
    }

    pub fn store(&self, snapshot: Arc<MessageSnapshot>) -> StoreResult {
        let key = snapshot.key();
        let date = snapshot.date;
        let message_id = snapshot.message_id;
        let mut inner = self.lock();
        let entry = Cached::new(snapshot.owner_user_id, snapshot);
        if inner.messages.peek(&key).is_some_and(|cached| {
            cached.owner != entry.owner || cached.expired(&inner.limited, entry.received)
        }) {
            inner.discard(&key);
        }
        let (chat, result) = if let Some(current) = inner.messages.get_mut(&key) {
            if current.value.edit_date > entry.value.edit_date || current.value == entry.value {
                return StoreResult::Ignored;
            }
            let previous = std::mem::replace(current, entry).value;
            if previous.date == date {
                return StoreResult::Replaced(previous);
            }
            inner.remove_activity(&key.chat, &previous);
            (key.chat, StoreResult::Replaced(previous))
        } else {
            let chat = key.chat.clone();
            if let Some((old_key, old)) = inner.messages.push(key, entry) {
                inner.remove_activity(&old_key.chat, &old.value);
                inner.suppressed_deletes.pop(&old_key);
                inner.prank_messages.pop(&old_key);
            }
            (chat, StoreResult::Inserted)
        };
        inner
            .activity
            .entry(chat)
            .or_default()
            .insert((date, message_id));
        result
    }

    pub fn take_deleted(&self, chat: &ChatKey, message_ids: &[i64]) -> DeletedMessages {
        let mut inner = self.lock();
        let now = Instant::now();
        let mut cached = inner.activity.get(chat).map(BTreeSet::len);
        let mut snapshots = Vec::with_capacity(cached.unwrap_or_default().min(message_ids.len()));
        let mut key = MessageKey {
            chat: chat.clone(),
            message_id: 0,
        };
        for &message_id in message_ids {
            key.message_id = message_id;
            let suppressed = inner.suppressed_deletes.pop(&key).is_some();
            let prank = inner.prank_messages.pop(&key).is_some();
            if let Some(entry) = inner.messages.pop(&key) {
                inner.remove_activity(chat, &entry.value);
                if entry.expired(&inner.limited, now) {
                    cached = cached
                        .and_then(|size| size.checked_sub(1))
                        .filter(|&size| size > 0);
                    continue;
                }
                let snapshot = entry.value;
                if !suppressed && !prank && !snapshot.is_owner_message {
                    snapshots.push(Arc::unwrap_or_clone(snapshot));
                }
            }
        }
        DeletedMessages {
            snapshots,
            cleared_chat_size: cached.filter(|_| !inner.activity.contains_key(chat)),
        }
    }

    pub fn latest_activity_before(&self, chat: &ChatKey, before: Timestamp) -> Option<Timestamp> {
        self.lock()
            .activity
            .get(chat)?
            .range(..(before, i64::MIN))
            .next_back()
            .map(|&(date, _)| date)
    }

    pub fn replace_chat_photo(
        &self,
        chat: ChatKey,
        owner: Option<i64>,
        photo: ChatPhotoState,
    ) -> Option<ChatPhotoState> {
        let mut inner = self.lock();
        let previous = inner.chat_photos.put(chat, Cached::new(owner, photo))?;
        (previous.owner == owner && !previous.expired(&inner.limited, Instant::now()))
            .then_some(previous.value)
    }

    pub fn suppress_delete_notification(&self, key: MessageKey) {
        self.lock().suppressed_deletes.put(key, ());
    }

    pub fn forget_suppressed(&self, key: &MessageKey) {
        self.lock().suppressed_deletes.pop(key);
    }

    pub fn remember_prank_message(&self, key: MessageKey) {
        self.lock().prank_messages.put(key, ());
    }

    pub fn is_prank_message(&self, key: &MessageKey) -> bool {
        self.lock().prank_messages.contains(key)
    }

    pub fn clear_connection(&self, connection_id: &str) {
        let mut inner = self.lock();
        inner
            .activity
            .retain(|chat, _| chat.connection_id.as_ref() != connection_id);
        remove_where(&mut inner.chat_photos, |chat, _| {
            chat.connection_id.as_ref() == connection_id
        });
        let matches = |key: &MessageKey| key.chat.connection_id.as_ref() == connection_id;
        remove_where(&mut inner.messages, |key, _| matches(key));
        remove_where(&mut inner.suppressed_deletes, |key, _| matches(key));
        remove_where(&mut inner.prank_messages, |key, _| matches(key));
    }
}

fn remove_where<K: Clone + Eq + Hash, V>(
    cache: &mut LruCache<K, V>,
    matches: impl Fn(&K, &V) -> bool,
) {
    let stale: Vec<K> = cache
        .iter()
        .filter(|(key, value)| matches(key, value))
        .map(|(key, _)| key.clone())
        .collect();
    for key in &stale {
        cache.pop(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::snapshot::{ContentKind, UNKNOWN_CONTENT};

    fn snapshot(message_id: i64, date: u64) -> MessageSnapshot {
        MessageSnapshot {
            business_connection_id: Arc::from("c"),
            owner_user_id: Some(1),
            chat_id: 10,
            message_id,
            sender_name: "A".to_owned(),
            sender_user_id: Some(2),
            sender_username: None,
            is_owner_message: false,
            date: Timestamp::from_unix(date as i64),
            edit_date: None,
            content: ContentKind::Text,
            description: UNKNOWN_CONTENT.to_owned(),
            text: Some("hi".to_owned()),
            caption: None,
            text_entities: Vec::new(),
            caption_entities: Vec::new(),
            file_id: None,
            file_name: None,
            sticker_emoji: None,
            sticker_set_name: None,
            forward_origin: None,
            media_group_id: None,
        }
    }

    #[test]
    fn a_day_limit_is_per_owner_and_never_resurrects_expired_content() {
        let store = MessageStore::new(NonZeroUsize::new(5).unwrap(), HashSet::new());
        let chat = ChatKey::new("c", 10);
        let other_chat = ChatKey::new("other", 10);
        let mut other = snapshot(1, 200);
        other.business_connection_id = Arc::from("other");
        other.owner_user_id = Some(2);
        store.store(Arc::new(other.clone()));
        store.store(Arc::new(snapshot(1, 100)));
        store.store(Arc::new(snapshot(2, 101)));
        store.replace_chat_photo(chat.clone(), Some(1), ChatPhotoState::default());
        let at = Timestamp::from_unix(100);
        store.set_card_reply(1, 42, at, "old".into());
        store.set_card_reply(2, 42, at, "other".into());
        let later = Instant::now() + hours(24);
        store.lock().purge(None, later);
        assert_eq!(
            store.latest_activity_before(&chat, Timestamp::now()),
            Some(Timestamp::from_unix(101))
        );
        store.set_short_retention(1, true);
        store.lock().purge(None, later);
        assert!(store.take_deleted(&chat, &[1, 2]).snapshots.is_empty());
        assert_eq!(store.latest_activity_before(&chat, Timestamp::now()), None);
        assert!(
            store
                .replace_chat_photo(chat.clone(), Some(1), ChatPhotoState::default())
                .is_none()
        );
        assert_eq!(store.card_reply(1, 42, at), None);
        assert_eq!(store.card_reply(2, 42, at).as_deref(), Some("other"));
        assert_eq!(store.take_deleted(&other_chat, &[1]).snapshots, vec![other]);
    }

    #[test]
    fn expired_messages_cannot_be_quoted_between_sweeps() {
        let store = MessageStore::new(NonZeroUsize::new(5).unwrap(), HashSet::from([1]));
        let chat = ChatKey::new("c", 10);
        for id in 1..=3 {
            store.store(Arc::new(snapshot(id, 100)));
        }
        for (_, entry) in store.lock().messages.iter_mut() {
            entry.received -= hours(24);
        }
        let deleted = store.take_deleted(&chat, &[1]);
        assert!(deleted.snapshots.is_empty());
        let mut edit = snapshot(2, 100);
        edit.text = Some("new version".into());
        assert!(matches!(
            store.store(Arc::new(edit.clone())),
            StoreResult::Inserted
        ));
        store.set_short_retention(1, false);
        assert_eq!(store.take_deleted(&chat, &[2, 3]).snapshots, [edit]);
    }

    #[test]
    fn clearing_an_owner_keeps_other_owners_and_the_retention_setting() {
        let store = MessageStore::new(NonZeroUsize::new(5).unwrap(), HashSet::from([1]));
        let mut other = snapshot(1, 200);
        other.business_connection_id = Arc::from("other");
        other.owner_user_id = Some(2);
        store.store(Arc::new(other.clone()));
        store.store(Arc::new(snapshot(1, 100)));
        store.remember_prank_message(MessageKey::new("c", 10, 1));
        store.clear_owner(1);
        assert!(store.short_retention(1));
        assert_eq!(
            store.latest_activity_before(&ChatKey::new("c", 10), Timestamp::now()),
            None
        );
        assert!(!store.is_prank_message(&MessageKey::new("c", 10, 1)));
        assert_eq!(
            store
                .take_deleted(&ChatKey::new("other", 10), &[1])
                .snapshots,
            [other]
        );
    }

    #[test]
    fn activity_tracks_edits_eviction_and_equal_dates() {
        let store = MessageStore::new(NonZeroUsize::new(3).unwrap(), HashSet::new());
        let chat = ChatKey::new("c", 10);
        let before = |time| store.latest_activity_before(&chat, Timestamp::from_unix(time));
        for (id, date) in [(1, 200), (2, 100), (3, 200)] {
            store.store(Arc::new(snapshot(id, date)));
        }
        assert_eq!(before(200), Some(Timestamp::from_unix(100)));
        let StoreResult::Replaced(old) = store.store(Arc::new(snapshot(1, 300))) else {
            panic!("expected an update to a cached message");
        };
        assert_eq!(old.date, Timestamp::from_unix(200));
        assert_eq!(before(300), Some(Timestamp::from_unix(200)));
        store.store(Arc::new(snapshot(4, 400)));
        assert_eq!(before(200), None);
        store.take_deleted(&chat, &[3]);
        assert_eq!(before(300), None);
        assert_eq!(before(400), Some(Timestamp::from_unix(300)));
    }

    #[test]
    fn replay_and_older_edits_cannot_replace_the_latest_content() {
        let store = MessageStore::new(NonZeroUsize::new(2).unwrap(), HashSet::new());
        let mut edit = snapshot(1, 100);
        edit.edit_date = Some(Timestamp::from_unix(120));
        store.store(Arc::new(edit.clone()));
        assert!(matches!(
            store.store(Arc::new(edit.clone())),
            StoreResult::Ignored
        ));
        edit.text = Some("changed in the same second".into());
        assert!(matches!(
            store.store(Arc::new(edit.clone())),
            StoreResult::Replaced(_)
        ));
        let mut earlier = snapshot(1, 100);
        earlier.edit_date = Some(Timestamp::from_unix(110));
        assert!(matches!(
            store.store(Arc::new(earlier)),
            StoreResult::Ignored
        ));
        assert!(matches!(
            store.store(Arc::new(snapshot(1, 100))),
            StoreResult::Ignored
        ));
        let deleted = store.take_deleted(&ChatKey::new("c", 10), &[1]);
        assert_eq!(deleted.snapshots, [edit]);
        assert_eq!(deleted.cleared_chat_size, Some(1));
    }

    #[test]
    fn deletion_consumes_markers_and_returns_each_visible_message_once() {
        let store = MessageStore::new(NonZeroUsize::new(5).unwrap(), HashSet::new());
        let chat = ChatKey::new("c", 10);
        for id in 1..=5 {
            store.store(Arc::new(snapshot(id, 100)));
        }
        store.suppress_delete_notification(MessageKey::new("c", 10, 1));
        store.remember_prank_message(MessageKey::new("c", 10, 3));
        store.store(Arc::new(snapshot(3, 101)));
        let partial = store.take_deleted(&chat, &[4, 1, 4, 99, 2]);
        assert_eq!(partial.snapshots, vec![snapshot(4, 100), snapshot(2, 100)]);
        assert_eq!(partial.cleared_chat_size, None);
        let rest = store.take_deleted(&chat, &[5, 3, 4]);
        assert_eq!(rest.snapshots, vec![snapshot(5, 100)]);
        assert_eq!(rest.cleared_chat_size, Some(2));
        for id in [1, 3] {
            store.store(Arc::new(snapshot(id, 200)));
        }
        assert_eq!(store.take_deleted(&chat, &[1, 3]).snapshots.len(), 2);
    }

    #[test]
    fn clearing_a_chat_counts_each_cached_id_once_including_suppressed_messages() {
        let store = MessageStore::new(NonZeroUsize::new(5).unwrap(), HashSet::new());
        let chat = ChatKey::new("c", 10);
        for id in 1..=5 {
            store.store(Arc::new(snapshot(id, 100)));
        }
        store.suppress_delete_notification(MessageKey::new("c", 10, 4));
        let cleared = store.take_deleted(&chat, &[6, 5, 5, 4, 3, 2, 1]);
        assert_eq!(cleared.cleared_chat_size, Some(5));
        assert_eq!(cleared.snapshots.len(), 4);
        assert_eq!(
            store
                .take_deleted(&chat, &[1, 2, 3, 4, 5])
                .cleared_chat_size,
            None
        );
    }

    #[test]
    fn clearing_a_connection_keeps_other_chats_and_removes_photos() {
        let store = MessageStore::new(NonZeroUsize::new(4).unwrap(), HashSet::new());
        let chat = ChatKey::new("c", 10);
        store.store(Arc::new(snapshot(1, 1)));
        let mut other = snapshot(1, 2);
        other.business_connection_id = Arc::from("other");
        store.store(Arc::new(other.clone()));
        store.replace_chat_photo(chat.clone(), Some(1), ChatPhotoState::default());
        store.clear_connection("c");
        assert!(store.take_deleted(&chat, &[1]).snapshots.is_empty());
        assert_eq!(store.latest_activity_before(&chat, Timestamp::now()), None);
        assert!(
            store
                .replace_chat_photo(chat, Some(1), ChatPhotoState::default())
                .is_none()
        );
        assert_eq!(
            store
                .take_deleted(&ChatKey::new("other", 10), &[1])
                .snapshots,
            vec![other]
        );
    }
}
