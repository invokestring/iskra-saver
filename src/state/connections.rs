use std::collections::{HashMap, HashSet};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use paperplane::types::BusinessConnection;

use crate::db::Database;
use crate::error::Result;
use crate::models::business::ConnectionRecord;
use crate::util::time::Timestamp;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Right {
    Reply,
    DeleteAllMessages,
    EditName,
}

impl Right {
    fn is_held_by(self, record: &ConnectionRecord) -> bool {
        match self {
            Self::Reply => record.can_reply,
            Self::DeleteAllMessages => record.can_delete_all_messages,
            Self::EditName => record.can_edit_name,
        }
    }
}

pub fn record_of(connection: &BusinessConnection) -> ConnectionRecord {
    let rights = connection.rights.as_ref();
    ConnectionRecord {
        connection_id: connection.id.clone(),
        user_id: connection.user.id.0,
        user_chat_id: connection.user_chat_id.0,
        user_name: display_name(connection),
        connected_at: Timestamp::from_unix(connection.date.0),
        can_reply: rights.is_some_and(|rights| rights.can_reply),
        can_delete_all_messages: rights.is_some_and(|rights| rights.can_delete_all_messages),
        can_delete_sent_messages: rights.is_some_and(|rights| rights.can_delete_sent_messages),
        can_edit_name: rights.is_some_and(|rights| rights.can_edit_name),
        can_view_gifts_and_stars: rights.is_some_and(|rights| rights.can_view_gifts_and_stars),
    }
}

fn display_name(connection: &BusinessConnection) -> String {
    let user = &connection.user;
    let name = [Some(user.first_name.as_str()), user.last_name.as_deref()]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if !name.is_empty() {
        return name;
    }
    match user.username.as_deref() {
        Some(username) => format!("@{username}"),
        None => format!("ID {}", user.id.0),
    }
}

#[derive(Default)]
struct Registry {
    records: HashMap<String, ConnectionRecord>,
    by_owner: HashMap<i64, Vec<String>>,
    verified: HashSet<String>,
}

impl Registry {
    fn insert(&mut self, record: ConnectionRecord) {
        let id = record.connection_id.clone();
        let owner = record.user_id;
        if let Some(previous) = self.records.insert(id.clone(), record) {
            if previous.user_id == owner {
                return;
            }
            self.detach(previous.user_id, &id);
        }
        self.by_owner.entry(owner).or_default().push(id);
    }

    fn remove(&mut self, id: &str) {
        self.verified.remove(id);
        if let Some(record) = self.records.remove(id) {
            self.detach(record.user_id, id);
        }
    }

    fn detach(&mut self, owner: i64, id: &str) {
        if let Some(ids) = self.by_owner.get_mut(&owner) {
            ids.retain(|current| current != id);
            if ids.is_empty() {
                self.by_owner.remove(&owner);
            }
        }
    }

    fn verified_record(&self, id: &str) -> Option<&ConnectionRecord> {
        self.verified.contains(id).then(|| &self.records[id])
    }

    fn ids(&self, owner: i64) -> &[String] {
        self.by_owner
            .get(&owner)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
}

pub struct ConnectionRegistry {
    db: Arc<Database>,
    registry: RwLock<Registry>,
}

impl ConnectionRegistry {
    pub async fn load(db: Arc<Database>) -> Result<Self> {
        let mut registry = Registry::default();
        for record in db.connections.all().await? {
            registry.insert(record);
        }
        Ok(Self {
            db,
            registry: RwLock::new(registry),
        })
    }

    fn read(&self) -> RwLockReadGuard<'_, Registry> {
        self.registry.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, Registry> {
        self.registry
            .write()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub async fn register(&self, connection: &BusinessConnection) -> Result<()> {
        let record = record_of(connection);
        let id = &connection.id;
        let changed = self.read().records.get(id) != Some(&record);
        if changed {
            self.mark_unverified(id);
            self.db.connections.save(&record).await?;
        }
        let mut registry = self.write();
        if changed {
            registry.insert(record);
        }
        registry.verified.insert(id.clone());
        Ok(())
    }

    pub async fn unregister(&self, connection_id: &str) -> Result<()> {
        if self.read().records.contains_key(connection_id) {
            self.mark_unverified(connection_id);
            self.db.connections.remove(connection_id).await?;
            self.write().remove(connection_id);
        }
        Ok(())
    }

    pub fn mark_unverified(&self, connection_id: &str) {
        self.write().verified.remove(connection_id);
    }

    pub fn is_verified(&self, connection_id: &str) -> bool {
        self.read().verified.contains(connection_id)
    }

    pub fn owner_of(&self, connection_id: &str) -> Option<i64> {
        self.read()
            .records
            .get(connection_id)
            .map(|record| record.user_id)
    }

    pub fn target_chat_of(&self, connection_id: &str) -> Option<i64> {
        self.read()
            .verified_record(connection_id)
            .map(|record| record.user_chat_id)
    }

    pub fn has_right(&self, connection_id: &str, right: Right) -> bool {
        self.read()
            .verified_record(connection_id)
            .is_some_and(|record| right.is_held_by(record))
    }

    pub fn is_owner_message(&self, connection_id: &str, sender_user_id: Option<i64>) -> bool {
        sender_user_id.is_some_and(|sender| self.owner_of(connection_id) == Some(sender))
    }

    pub fn has_active_connection(&self, user_id: i64) -> bool {
        let registry = self.read();
        registry
            .ids(user_id)
            .iter()
            .any(|id| registry.verified.contains(id))
    }

    pub fn has_saved_connection(&self, user_id: i64) -> bool {
        self.read().by_owner.contains_key(&user_id)
    }

    pub fn saved_connection_ids(&self, user_id: i64) -> Vec<String> {
        self.read().ids(user_id).to_vec()
    }

    pub fn user_has_right(&self, user_id: i64, right: Right) -> bool {
        let registry = self.read();
        registry
            .ids(user_id)
            .iter()
            .filter_map(|id| registry.verified_record(id))
            .any(|record| right.is_held_by(record))
    }

    pub fn all_connection_ids(&self) -> Vec<String> {
        self.read().records.keys().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, owner: i64) -> ConnectionRecord {
        let connection = serde_json::from_value(serde_json::json!({
            "id": id, "user_chat_id": owner, "date": 123, "is_enabled": true,
            "user": { "id": owner, "first_name": "A", "is_bot": false }
        }))
        .unwrap();
        record_of(&connection)
    }

    #[test]
    fn owner_index_tracks_repeated_updates_moves_and_removal() {
        let mut registry = Registry::default();
        registry.insert(record("a", 1));
        registry.insert(record("b", 1));
        registry.insert(record("a", 1));
        assert_eq!(registry.ids(1), ["a", "b"]);
        registry.insert(record("a", 2));
        assert_eq!(registry.ids(1), ["b"]);
        assert_eq!(registry.ids(2), ["a"]);
        registry.verified.insert("a".into());
        registry.remove("a");
        assert!(!registry.by_owner.contains_key(&2));
        assert!(!registry.verified.contains("a"));
        assert_eq!(registry.ids(1), ["b"]);
    }
}
