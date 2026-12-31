use std::num::NonZeroUsize;
use std::sync::Arc;

use paperplane::Bot;

use crate::config::{MESSAGE_CACHE_CAPACITY, Paths};
use crate::db::Database;
use crate::error::{Error, Result};
use crate::runtime::tasks::TaskSupervisor;
use crate::services::access::AccessControl;
use crate::services::business::{BusinessHub, DeliveryPolicy, OwnerNotifier};
use crate::services::flags::BotFlags;
use crate::services::profiles::UserProfiles;
use crate::services::subscription::SubscriptionGate;
use crate::services::zones::OwnerZones;
use crate::state::connections::ConnectionRegistry;
use crate::state::message_store::MessageStore;
use crate::telegram::delivery::Delivery;
use crate::telegram::reachability::Reachability;

pub struct Core {
    pub bot: Bot,
    pub db: Arc<Database>,
    pub paths: Paths,
    pub bot_username: String,
    pub tasks: Arc<TaskSupervisor>,
    pub reachability: Arc<Reachability>,
    pub delivery: Arc<Delivery>,
    pub connections: Arc<ConnectionRegistry>,
    pub messages: Arc<MessageStore>,
    pub flags: Arc<BotFlags>,
    pub profiles: Arc<UserProfiles>,
    pub access: Arc<AccessControl>,
    pub zones: Arc<OwnerZones>,
    pub policy: Arc<DeliveryPolicy>,
    pub business: Arc<BusinessHub>,
    pub notifier: Arc<OwnerNotifier>,
}

impl Core {
    pub async fn assemble(
        bot: Bot,
        db: Arc<Database>,
        paths: Paths,
        bot_username: String,
    ) -> Result<Self> {
        let capacity = NonZeroUsize::new(MESSAGE_CACHE_CAPACITY)
            .ok_or_else(|| Error::invalid("message cache capacity must be positive"))?;
        let reachability = Arc::new(Reachability::new(Arc::clone(&db)));
        let delivery = Arc::new(Delivery::new(
            bot.clone(),
            Arc::clone(&db),
            paths.clone(),
            Arc::clone(&reachability),
        ));
        let connections = Arc::new(ConnectionRegistry::load(Arc::clone(&db)).await?);
        let profiles = Arc::new(UserProfiles::new(
            Arc::clone(&db),
            Arc::clone(&delivery),
            Arc::clone(&reachability),
            Arc::clone(&connections),
        ));
        let subscription = Arc::new(SubscriptionGate::new(
            Arc::clone(&db),
            Arc::clone(&delivery),
            Arc::clone(&reachability),
            Arc::clone(&profiles),
        ));
        let flags = Arc::new(BotFlags::new(Arc::clone(&db)));
        let access = Arc::new(AccessControl::new(
            Arc::clone(&db),
            Arc::clone(&flags),
            Arc::clone(&profiles),
            Arc::clone(&subscription),
        ));
        let zones = Arc::new(OwnerZones::new(Arc::clone(&db)));
        let limited = db.maintenance.short_retention_owners().await?;
        let messages = Arc::new(MessageStore::new(capacity, limited));
        let policy = Arc::new(DeliveryPolicy::new(
            Arc::clone(&db),
            Arc::clone(&flags),
            Arc::clone(&access),
            Arc::clone(&subscription),
            Arc::clone(&connections),
        ));
        let business = Arc::new(BusinessHub::new(
            Arc::clone(&delivery),
            Arc::clone(&connections),
            Arc::clone(&messages),
            Arc::clone(&profiles),
            Arc::clone(&subscription),
            Arc::clone(&access),
        ));
        let notifier = Arc::new(OwnerNotifier::new(
            Arc::clone(&db),
            Arc::clone(&delivery),
            Arc::clone(&connections),
            Arc::clone(&policy),
        ));
        Ok(Self {
            flags,
            zones,
            messages,
            policy,
            business,
            notifier,
            tasks: Arc::new(TaskSupervisor::new()),
            bot,
            db,
            paths,
            bot_username,
            reachability,
            delivery,
            connections,
            profiles,
            access,
        })
    }
}
