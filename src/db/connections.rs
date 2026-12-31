use tarant::{Client, Iter, Space};

use crate::error::Result;
use crate::models::business::{ChatControl, ConnectionRecord};

pub struct ConnectionRepository {
    connections: Space<ConnectionRecord>,
    controls: Space<ChatControl>,
}

impl ConnectionRepository {
    pub(super) fn new(client: &Client) -> Self {
        Self {
            connections: client.space("business_connections"),
            controls: client.space("chat_controls"),
        }
    }

    pub async fn all(&self) -> Result<Vec<ConnectionRecord>> {
        Ok(self.connections.select(()).iterator(Iter::All).await?)
    }

    pub async fn save(&self, record: &ConnectionRecord) -> Result<()> {
        self.connections.replace(record).await?;
        Ok(())
    }

    pub async fn remove(&self, connection_id: &str) -> Result<()> {
        self.connections.delete(connection_id).await?;
        Ok(())
    }

    pub async fn is_muted(&self, connection_id: &str, chat_id: i64) -> Result<bool> {
        Ok(self
            .controls
            .get((connection_id, chat_id))
            .await?
            .is_some_and(|control| control.muted))
    }

    pub async fn set_muted(&self, connection_id: &str, chat_id: i64, muted: bool) -> Result<()> {
        self.controls
            .replace(&ChatControl {
                connection_id: connection_id.to_owned(),
                chat_id,
                muted,
            })
            .await?;
        Ok(())
    }
}
