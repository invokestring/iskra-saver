use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, PoisonError, RwLock, Weak};

use futures_util::{StreamExt, stream};
use paperplane::types::BusinessConnection;

use crate::error::{Result, TelegramFailure};
use crate::services::access::{AccessControl, Admission, is_admin};
use crate::services::profiles::UserProfiles;
use crate::services::subscription::SubscriptionGate;
use crate::state::connections::{ConnectionRegistry, Right};
use crate::state::message_store::MessageStore;
use crate::telegram::delivery::{Delivery, Outgoing, Target};
use crate::util::limits::KeyedLocks;
use crate::util::text::log_tail;

const RESTORE_CONCURRENCY: usize = 4;

pub type ListenerFuture<'a> = Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>>;

#[derive(Debug, Clone, Copy)]
pub enum ConnectionEvent<'a> {
    Refreshed(&'a BusinessConnection),
    Enabled {
        connection: &'a BusinessConnection,
        owner_allowed: bool,
    },
    Disabling {
        connection_id: &'a str,
    },
    Forgotten {
        connection_id: &'a str,
    },
    OwnerDisconnected {
        owner_user_id: i64,
    },
}

pub trait ConnectionListener: Send + Sync {
    fn notify<'a>(self: Arc<Self>, event: ConnectionEvent<'a>) -> ListenerFuture<'a>;
}

pub struct BusinessHub {
    delivery: Arc<Delivery>,
    connections: Arc<ConnectionRegistry>,
    messages: Arc<MessageStore>,
    profiles: Arc<UserProfiles>,
    subscription: Arc<SubscriptionGate>,
    access: Arc<AccessControl>,
    listeners: RwLock<Vec<Weak<dyn ConnectionListener>>>,
    registrations: KeyedLocks<String>,
}

impl BusinessHub {
    pub fn new(
        delivery: Arc<Delivery>,
        connections: Arc<ConnectionRegistry>,
        messages: Arc<MessageStore>,
        profiles: Arc<UserProfiles>,
        subscription: Arc<SubscriptionGate>,
        access: Arc<AccessControl>,
    ) -> Self {
        Self {
            delivery,
            connections,
            messages,
            profiles,
            subscription,
            access,
            listeners: RwLock::default(),
            registrations: KeyedLocks::new(),
        }
    }

    pub fn subscribe<T: ConnectionListener + 'static>(&self, listener: &Arc<T>) {
        let listener = Arc::downgrade(listener);
        self.listeners
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .push(listener);
    }

    async fn publish(&self, event: ConnectionEvent<'_>) {
        let listeners = self
            .listeners
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter_map(Weak::upgrade)
            .collect::<Vec<_>>();
        for listener in listeners {
            if let Err(error) = listener.notify(event).await {
                tracing::warn!("Business connection listener failed: {error}");
            }
        }
    }

    pub async fn fetch(&self, connection_id: &str) -> Result<Option<BusinessConnection>> {
        let _registration = self.registrations.hold(connection_id.to_owned()).await;
        self.fetch_locked(connection_id).await
    }

    async fn fetch_locked(&self, connection_id: &str) -> Result<Option<BusinessConnection>> {
        match self
            .delivery
            .bot()
            .get_business_connection(connection_id)
            .await
        {
            Ok(connection) if connection.is_enabled => Ok(Some(connection)),
            Ok(_) => {
                self.forget_locked(connection_id).await?;
                Ok(None)
            }
            Err(error) if error.is_business_connection_invalid() => {
                self.forget_locked(connection_id).await?;
                Ok(None)
            }
            Err(error) => {
                self.connections.mark_unverified(connection_id);
                tracing::warn!(
                    "Failed to fetch business connection {}: {error}",
                    log_tail(Some(connection_id))
                );
                Ok(None)
            }
        }
    }

    pub async fn refresh(&self, connection_id: &str) -> Result<bool> {
        let _registration = self.registrations.hold(connection_id.to_owned()).await;
        self.refresh_locked(connection_id).await
    }

    async fn refresh_locked(&self, connection_id: &str) -> Result<bool> {
        if connection_id.is_empty() {
            return Ok(false);
        }
        let Some(connection) = self.fetch_locked(connection_id).await? else {
            return Ok(false);
        };
        self.connections.register(&connection).await?;
        self.profiles.sync(&connection.user, None).await?;
        if !is_admin(connection.user.id.0) {
            self.subscription
                .refresh(connection.user.id.0, None)
                .await?;
        }
        self.publish(ConnectionEvent::Refreshed(&connection)).await;
        Ok(true)
    }

    pub async fn has_fresh_right(&self, connection_id: &str, right: Right) -> Result<bool> {
        if !self.connections.has_right(connection_id, right) {
            self.refresh(connection_id).await?;
        }
        Ok(self.connections.has_right(connection_id, right))
    }

    pub async fn ensure_registered(&self, connection_id: &str) -> Result<bool> {
        if self.connections.is_verified(connection_id) {
            return Ok(true);
        }
        let _registration = self.registrations.hold(connection_id.to_owned()).await;
        if self.connections.is_verified(connection_id) {
            return Ok(true);
        }
        self.refresh_locked(connection_id).await
    }

    pub async fn unregister(&self, connection_id: &str) -> Result<()> {
        let _registration = self.registrations.hold(connection_id.to_owned()).await;
        self.forget_locked(connection_id).await
    }

    async fn forget_locked(&self, connection_id: &str) -> Result<()> {
        self.connections.mark_unverified(connection_id);
        self.messages.clear_connection(connection_id);
        self.connections.unregister(connection_id).await?;
        self.publish(ConnectionEvent::Forgotten { connection_id })
            .await;
        Ok(())
    }

    pub async fn restore_saved(&self) {
        stream::iter(self.connections.all_connection_ids())
            .for_each_concurrent(RESTORE_CONCURRENCY, |connection_id| async move {
                if let Err(error) = self.ensure_registered(&connection_id).await {
                    tracing::warn!(
                        "Failed to restore saved connection {}: {error}",
                        log_tail(Some(&connection_id))
                    );
                }
            })
            .await;
    }

    pub async fn handle_update(&self, connection: &BusinessConnection) -> Result<()> {
        let connection_id = connection.id.as_str();
        let registration = self.registrations.hold(connection_id.to_owned()).await;
        if connection.is_enabled {
            self.connections.register(connection).await?;
            drop(registration);
            return self.handle_enabled(connection).await;
        }
        let owner = self.connections.owner_of(connection_id);
        tracing::info!(
            "Business connection {} disabled for owner {owner:?}",
            log_tail(Some(connection_id))
        );
        self.publish(ConnectionEvent::Disabling { connection_id })
            .await;
        self.forget_locked(connection_id).await?;
        if let Some(owner_user_id) =
            owner.filter(|owner| !self.connections.has_active_connection(*owner))
        {
            self.publish(ConnectionEvent::OwnerDisconnected { owner_user_id })
                .await;
        }
        Ok(())
    }

    async fn handle_enabled(&self, connection: &BusinessConnection) -> Result<()> {
        let connection_id = connection.id.as_str();
        tracing::info!(
            "Business connection {} registered for owner {}, rights: reply={} delete={}",
            log_tail(Some(connection_id)),
            connection.user.id,
            self.connections.has_right(connection_id, Right::Reply),
            self.connections
                .has_right(connection_id, Right::DeleteAllMessages),
        );
        let owner_allowed = matches!(
            self.access.check(&connection.user, None).await?,
            Admission::Allowed
        );
        self.publish(ConnectionEvent::Enabled {
            connection,
            owner_allowed,
        })
        .await;
        Ok(())
    }

    pub async fn target_chat(&self, connection_id: &str) -> Result<Option<i64>> {
        if !self.ensure_registered(connection_id).await? {
            return Ok(None);
        }
        Ok(self.connections.target_chat_of(connection_id))
    }

    pub async fn send_connection_message(&self, connection_id: &str, text: &str) -> Result<bool> {
        let Some(chat_id) = self.target_chat(connection_id).await? else {
            return Ok(false);
        };
        match self
            .delivery
            .send_html(&Target::chat(chat_id), text, Outgoing::without_preview())
            .await
        {
            Ok(_) => Ok(true),
            Err(error) => {
                tracing::warn!(
                    "Failed to send connection message for {}: {error}",
                    log_tail(Some(connection_id))
                );
                Ok(false)
            }
        }
    }
}
