mod mute;
mod prank;

use std::sync::Arc;
use std::time::Duration;

use paperplane::types::Message;

use self::mute::MutedChats;
use self::prank::{PRANK_COMMAND, PrankStart, Pranks};
use crate::db::Database;
use crate::error::Result;
use crate::runtime::tasks::TaskSupervisor;
use crate::services::access::is_admin;
use crate::services::business::{
    BusinessDeletion, BusinessHub, ConnectionEvent, ConnectionListener, DeliveryPolicy,
    ListenerFuture, OwnerNotifier,
};
use crate::services::profiles::UserProfiles;
use crate::state::connections::{ConnectionRegistry, Right};
use crate::state::message_store::MessageStore;
use crate::state::snapshot::MessageKey;
use crate::telegram::delivery::{Delivery, Outgoing, Target};

const MUTE_COMMAND: &str = "$mute";
const PRANK_STOP_COMMAND: &str = "$stopzaebu";
const REJECTION_LIFETIME: Duration = Duration::from_secs(10);
const PRANK_LIMIT_TEXT: &str =
    "За последние 24 часа вы уже запускали счёт 5 раз. Попробуйте позже.";
const PRANK_BUSY_TEXT: &str = "Сейчас счёт идёт в нескольких чатах. Попробуйте через пару минут.";

fn connection_of(message: &Message) -> &str {
    message
        .business_connection_id
        .as_deref()
        .unwrap_or_default()
}

pub struct CommandDeps {
    pub db: Arc<Database>,
    pub delivery: Arc<Delivery>,
    pub connections: Arc<ConnectionRegistry>,
    pub messages: Arc<MessageStore>,
    pub business: Arc<BusinessHub>,
    pub policy: Arc<DeliveryPolicy>,
    pub profiles: Arc<UserProfiles>,
    pub notifier: Arc<OwnerNotifier>,
    pub deletion: Arc<BusinessDeletion>,
    pub tasks: Arc<TaskSupervisor>,
}

pub struct BusinessCommands {
    deps: CommandDeps,
    muted: MutedChats,
    pranks: Arc<Pranks>,
}

impl BusinessCommands {
    pub fn new(deps: CommandDeps) -> Self {
        let pranks = Arc::new(Pranks::new(
            deps.delivery.bot().clone(),
            Arc::clone(&deps.db),
            Arc::clone(&deps.business),
            Arc::clone(&deps.tasks),
        ));
        Self {
            muted: MutedChats::new(Arc::clone(&deps.db)),
            pranks,
            deps,
        }
    }

    pub async fn handle(&self, message: &Message) -> Result<bool> {
        let (Some(text), Some(author)) = (message.text.as_deref(), message.from.as_ref()) else {
            return Ok(false);
        };
        let text = text.trim();
        if !text.starts_with('$') {
            return Ok(false);
        }
        let connection_id = connection_of(message);
        let author_id = author.id.0;
        let is_owner = || {
            self.deps
                .connections
                .is_owner_message(connection_id, Some(author_id))
        };
        if text == PRANK_STOP_COMMAND && (is_admin(author_id) || is_owner()) {
            self.deps.profiles.record_command(author_id, text).await?;
            self.pranks.stop(connection_id, message.chat.id.0);
            return Ok(true);
        }
        if !matches!(text, MUTE_COMMAND | PRANK_COMMAND) || !is_owner() {
            return Ok(false);
        }
        self.deps.profiles.record_command(author_id, text).await?;
        if self
            .deps
            .policy
            .should_deliver_outgoing(connection_id)
            .await?
        {
            if text == MUTE_COMMAND {
                self.toggle_mute(message).await?;
            } else {
                self.toggle_prank(message).await?;
            }
        }
        Ok(true)
    }

    async fn reply(&self, message: &Message, text: &str) -> Result<()> {
        let target = Target::reply_to(message);
        if self
            .deps
            .delivery
            .edit_html(
                &target,
                message.message_id,
                text,
                Outgoing::without_preview(),
            )
            .await
        {
            return Ok(());
        }
        match self
            .deps
            .delivery
            .send_html(&target, text, Outgoing::without_preview())
            .await
        {
            Ok(_) => Ok(()),
            Err(error) => {
                tracing::warn!("Failed to answer a business command: {error}");
                match self.deps.connections.owner_of(connection_of(message)) {
                    Some(owner) => self.deps.notifier.send_action_log(owner, text).await,
                    None => Ok(()),
                }
            }
        }
    }

    pub async fn is_chat_muted(&self, connection_id: &str, chat_id: i64) -> Result<bool> {
        self.muted.is_muted(connection_id, chat_id).await
    }

    async fn toggle_mute(&self, message: &Message) -> Result<()> {
        let connection_id = connection_of(message);
        if !self
            .deps
            .business
            .has_fresh_right(connection_id, Right::DeleteAllMessages)
            .await?
        {
            return self
                .reply(message, "Для $mute разрешите боту удалять сообщения.")
                .await;
        }
        let text = if self.muted.toggle(connection_id, message.chat.id.0).await? {
            "Новые сообщения собеседника будут удаляться. Отправьте $mute ещё раз, чтобы остановить."
        } else {
            "Автоматическое удаление сообщений выключено."
        };
        self.reply(message, text).await
    }

    pub async fn delete_muted_message(&self, message: &Message) -> Result<bool> {
        self.deps
            .deletion
            .delete(
                connection_of(message),
                message.chat.id.0,
                message.message_id,
            )
            .await
    }

    async fn toggle_prank(&self, message: &Message) -> Result<()> {
        let connection_id = connection_of(message);
        let Some(author) = message.from.as_ref().map(|user| user.id.0) else {
            return Ok(());
        };
        let chat_id = message.chat.id.0;
        if !self
            .deps
            .business
            .has_fresh_right(connection_id, Right::Reply)
            .await?
        {
            self.deps
                .business
                .send_connection_message(
                    connection_id,
                    "Для $zaebu разрешите боту отвечать на сообщения.",
                )
                .await?;
            return Ok(());
        }
        match self
            .pranks
            .toggle(author, connection_id, chat_id, message.message_id)
            .await?
        {
            PrankStart::Started => {
                self.deps.messages.remember_prank_message(MessageKey::new(
                    connection_id,
                    chat_id,
                    message.message_id,
                ));
                Ok(())
            }
            PrankStart::Stopped => Ok(()),
            PrankStart::Busy => self.reject_prank(message, PRANK_BUSY_TEXT).await,
            PrankStart::LimitReached => self.reject_prank(message, PRANK_LIMIT_TEXT).await,
        }
    }

    async fn reject_prank(&self, message: &Message, text: &str) -> Result<()> {
        self.deps
            .delivery
            .edit_html(
                &Target::reply_to(message),
                message.message_id,
                text,
                Outgoing::default(),
            )
            .await;
        self.deps.deletion.delete_later(
            connection_of(message),
            message.chat.id.0,
            message.message_id,
            REJECTION_LIFETIME,
        );
        Ok(())
    }
}

impl ConnectionListener for BusinessCommands {
    fn notify<'a>(self: Arc<Self>, event: ConnectionEvent<'a>) -> ListenerFuture<'a> {
        Box::pin(async move {
            match event {
                ConnectionEvent::Disabling { connection_id } => {
                    self.pranks.stop_connection(connection_id)
                }
                ConnectionEvent::Forgotten { connection_id } => {
                    self.pranks.stop_connection(connection_id);
                    self.muted.forget_connection(connection_id);
                }
                ConnectionEvent::Refreshed(_)
                | ConnectionEvent::Enabled { .. }
                | ConnectionEvent::OwnerDisconnected { .. } => {}
            }
            Ok(())
        })
    }
}
