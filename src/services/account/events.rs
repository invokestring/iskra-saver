use std::sync::Arc;

use grammers_client::client::UpdateStream;

use super::{AccountService, lock};
use crate::config::ONLINER_REACTIVE_DELAY;
use crate::error::Result;
use crate::mtproto::{LiveSession, SessionEvent};

pub const PERIODIC_REASON: &str = "periodic";

impl AccountService {
    pub(super) async fn pump(self: Arc<Self>, live: Arc<LiveSession>, mut stream: UpdateStream) {
        let revoked = loop {
            match live.next_event(&mut stream).await {
                Ok(Some(event)) => self.dispatch(&live, event).await,
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!(
                        "Account client for {} disconnected: {error}",
                        live.owner_user_id
                    );
                    break crate::mtproto::is_session_revoked(&error);
                }
            }
        };
        self.handle_disconnect(&live, revoked).await;
    }

    async fn dispatch(&self, live: &LiveSession, event: SessionEvent) {
        match event {
            SessionEvent::PeerBlocked { user_id, blocked } => {
                if let Err(error) = self.on_peer_blocked(live, user_id, blocked).await {
                    tracing::warn!(
                        "Could not record a block change for {}: {error}",
                        live.owner_user_id
                    );
                }
            }
            SessionEvent::SelfOffline => self.on_self_offline(live.owner_user_id).await,
        }
    }

    async fn on_self_offline(&self, owner_user_id: i64) {
        if !self.keeps_online(owner_user_id) {
            return;
        }
        tracing::info!("Offline signal detected for owner {owner_user_id}");
        self.restore_online(owner_user_id, "offline-signal").await;
        if !ONLINER_REACTIVE_DELAY.is_zero() {
            tokio::time::sleep(ONLINER_REACTIVE_DELAY).await;
            self.restore_online(owner_user_id, "offline-signal-repeat")
                .await;
        }
    }

    async fn on_peer_blocked(&self, live: &LiveSession, user_id: i64, blocked: bool) -> Result<()> {
        let owner_user_id = live.owner_user_id;
        if blocked
            == self
                .db
                .owner_blocks
                .is_blocked_by_owner(owner_user_id, user_id)
                .await?
        {
            return Ok(());
        }
        if blocked && live.user(user_id).await.is_none_or(|user| user.is_bot()) {
            return Ok(());
        }
        if blocked {
            self.db
                .owner_blocks
                .mark_blocked(owner_user_id, user_id)
                .await?;
        } else {
            self.db
                .owner_blocks
                .mark_unblocked(owner_user_id, user_id)
                .await?;
        }
        Ok(())
    }

    pub(super) async fn reconcile_blocked(&self, live: &LiveSession) -> Result<()> {
        let owner_user_id = live.owner_user_id;
        let blocked = match live.blocked_user_ids().await {
            Ok(blocked) => blocked,
            Err(error) => {
                tracing::warn!(
                    "Could not read the blocked-users list for {owner_user_id}: {error}"
                );
                return Ok(());
            }
        };
        let ids: Vec<i64> = blocked.into_iter().collect();
        self.db
            .owner_blocks
            .replace_blocked(owner_user_id, &ids)
            .await?;
        tracing::info!(
            "Blocked-users list reconciled for owner {owner_user_id}: {} user(s)",
            ids.len()
        );
        Ok(())
    }

    pub(super) async fn restore_online(&self, owner_user_id: i64, reason: &str) {
        let Some(live) = self
            .live(owner_user_id)
            .filter(|_| lock(&self.keep_online).contains(&owner_user_id))
        else {
            return;
        };
        match self.policy.owner_may_receive(owner_user_id).await {
            Ok(true) => {}
            Ok(false) => {
                tracing::debug!(
                    "Online status for {owner_user_id} is paused: the owner has no access to the bot"
                );
                return;
            }
            Err(error) => {
                tracing::warn!("Could not check bot access of {owner_user_id}: {error}");
                return;
            }
        }
        match live.set_online().await {
            Ok(()) if reason == PERIODIC_REASON => {
                tracing::debug!("Online restored for owner {owner_user_id} ({reason})")
            }
            Ok(()) => tracing::info!("Online restored for owner {owner_user_id} ({reason})"),
            Err(error) => tracing::warn!(
                "Could not restore online status for {owner_user_id} ({reason}): {error}"
            ),
        }
    }
}
