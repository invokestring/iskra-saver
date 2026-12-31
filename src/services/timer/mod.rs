mod names;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use chrono::{Timelike, Utc};
use futures_util::StreamExt;
use futures_util::stream;
use paperplane::Bot;
use paperplane::types::BusinessConnection;

use self::names::NameMemory;
use crate::db::{Database, TimerChoice};
use crate::error::{Error, Result, TelegramFailure};
use crate::models::timer::TimerSettings;
use crate::runtime::tasks::TaskSupervisor;
use crate::services::business::{
    BusinessHub, ConnectionEvent, ConnectionListener, DeliveryPolicy, ListenerFuture,
};
use crate::services::zones::OwnerZones;
use crate::state::connections::{ConnectionRegistry, Right};
use crate::util::limits::KeyedLocks;
use crate::util::text::log_tail;
use crate::util::timer_name::{self, NameParts, TimerFormat, TimerPosition};
use crate::util::zone::{self, Zone};

const PARALLELISM: usize = 8;
const MAX_TIMEZONE_INPUT_CHARS: usize = 64;
const FALLBACK_FIRST_NAME: &str = "User";
const MOSCOW_ZONE: &str = "Europe/Moscow";
const SCHEDULER_TASK: &str = "timer-scheduler";
const MIN_SCHEDULER_DELAY: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerEnable {
    NotConfigured,
    NoConnection,
    NoEditNameRight,
    Enabled,
}

#[derive(Debug, thiserror::Error)]
pub enum TimerConfigError {
    #[error("unknown timer format")]
    UnknownFormat,
    #[error("unknown timer position")]
    UnknownPosition,
    #[error("timezone cannot be used")]
    UnusableTimezone,
    #[error("timezone was not recognised")]
    UnresolvedTimezone,
    #[error(transparent)]
    Storage(#[from] Error),
}

struct ChosenZone {
    timezone_id: String,
    timezone_label: Option<String>,
}

fn current_name(connection: &BusinessConnection) -> NameParts {
    NameParts {
        first_name: connection.user.first_name.clone(),
        last_name: connection.user.last_name.clone(),
    }
}

fn sanitized(name: &NameParts) -> NameParts {
    timer_name::sanitize_base_name(&name.first_name, name.last_name.as_deref())
}

fn rendered_name(settings: &TimerSettings) -> Option<NameParts> {
    let zone = Zone::parse(settings.timezone_id.as_deref().unwrap_or(MOSCOW_ZONE))?;
    let format = settings
        .format_key
        .as_deref()
        .and_then(TimerFormat::parse)
        .unwrap_or(TimerFormat::Square);
    let position = settings
        .position_key
        .as_deref()
        .and_then(TimerPosition::parse)
        .unwrap_or(TimerPosition::End);
    let clock = format.render(zone.local(Utc::now()));
    let mut base = timer_name::sanitize_base_name(
        settings
            .base_first_name
            .as_deref()
            .unwrap_or(FALLBACK_FIRST_NAME),
        settings.base_last_name.as_deref(),
    );
    if base.first_name.is_empty() {
        base.first_name.push_str(FALLBACK_FIRST_NAME);
    }
    Some(timer_name::build_name(&base, &clock, position))
}

fn delay_to_next_minute() -> Duration {
    let now = Utc::now();
    let into_minute =
        Duration::from_secs(now.second().into()) + Duration::from_nanos(now.nanosecond().into());
    Duration::from_secs(60)
        .saturating_sub(into_minute)
        .max(MIN_SCHEDULER_DELAY)
}

pub struct TimerDeps {
    pub bot: Bot,
    pub db: Arc<Database>,
    pub connections: Arc<ConnectionRegistry>,
    pub business: Arc<BusinessHub>,
    pub policy: Arc<DeliveryPolicy>,
    pub zones: Arc<OwnerZones>,
    pub tasks: Arc<TaskSupervisor>,
}

pub struct TimerService {
    deps: TimerDeps,
    active: Mutex<BTreeSet<i64>>,
    names: NameMemory,
    apply_locks: KeyedLocks<i64>,
    name_locks: KeyedLocks<String>,
    owner_locks: KeyedLocks<i64>,
}

impl TimerService {
    pub fn new(deps: TimerDeps) -> Self {
        Self {
            deps,
            active: Mutex::default(),
            names: NameMemory::default(),
            apply_locks: KeyedLocks::new(),
            name_locks: KeyedLocks::new(),
            owner_locks: KeyedLocks::new(),
        }
    }

    fn active(&self) -> MutexGuard<'_, BTreeSet<i64>> {
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_active(&self, owner_user_id: i64) -> bool {
        self.active().contains(&owner_user_id)
    }

    pub async fn settings(&self, owner_user_id: i64) -> Result<Option<TimerSettings>> {
        self.deps.db.timers.get(owner_user_id).await
    }

    async fn owner_has_rights(&self, owner_user_id: i64) -> Result<bool> {
        let connections = &self.deps.connections;
        if connections.user_has_right(owner_user_id, Right::EditName) {
            return Ok(true);
        }
        for connection_id in connections.saved_connection_ids(owner_user_id) {
            if !connections.has_right(&connection_id, Right::EditName) {
                self.deps.business.refresh(&connection_id).await?;
            }
        }
        Ok(connections.user_has_right(owner_user_id, Right::EditName))
    }

    pub async fn enable(self: &Arc<Self>, owner_user_id: i64) -> Result<TimerEnable> {
        let _owner = self.owner_locks.hold(owner_user_id).await;
        if !self
            .settings(owner_user_id)
            .await?
            .is_some_and(|settings| settings.is_configured())
        {
            return Ok(TimerEnable::NotConfigured);
        }
        if !self.deps.connections.has_saved_connection(owner_user_id) {
            return Ok(TimerEnable::NoConnection);
        }
        if !self.owner_has_rights(owner_user_id).await? {
            return Ok(TimerEnable::NoEditNameRight);
        }
        self.deps.db.timers.set_enabled(owner_user_id, true).await?;
        self.activate(&[owner_user_id]);
        self.apply(owner_user_id, false).await?;
        Ok(TimerEnable::Enabled)
    }

    pub async fn disable(&self, owner_user_id: i64) -> Result<()> {
        let _owner = self.owner_locks.hold(owner_user_id).await;
        self.deps
            .db
            .timers
            .set_enabled(owner_user_id, false)
            .await?;
        self.deactivate(owner_user_id);
        self.apply(owner_user_id, true).await
    }

    pub async fn configure(
        self: &Arc<Self>,
        owner_user_id: i64,
        timezone_input: Option<&str>,
        format_key: &str,
        position_key: &str,
    ) -> std::result::Result<(), TimerConfigError> {
        let _owner = self.owner_locks.hold(owner_user_id).await;
        let format = TimerFormat::parse(format_key).ok_or(TimerConfigError::UnknownFormat)?;
        let position =
            TimerPosition::parse(position_key).ok_or(TimerConfigError::UnknownPosition)?;
        let zone = self.choose_zone(owner_user_id, timezone_input).await?;
        let parsed_zone =
            Zone::parse(&zone.timezone_id).ok_or(TimerConfigError::UnusableTimezone)?;
        let choice = TimerChoice {
            timezone_id: &zone.timezone_id,
            timezone_label: zone.timezone_label.as_deref(),
            format_key: format.key(),
            position_key: position.key(),
        };
        let settings = self
            .deps
            .db
            .timers
            .save_choice(owner_user_id, choice)
            .await?;
        self.deps.zones.set(owner_user_id, parsed_zone);
        if settings.enabled {
            self.activate(&[owner_user_id]);
            self.apply(owner_user_id, false).await?;
        }
        Ok(())
    }

    async fn choose_zone(
        &self,
        owner_user_id: i64,
        input: Option<&str>,
    ) -> std::result::Result<ChosenZone, TimerConfigError> {
        let Some(input) = input else {
            let settings = self.settings(owner_user_id).await?;
            let stored = settings
                .and_then(|settings| Some((settings.timezone_id?, settings.timezone_label)));
            let (timezone_id, timezone_label) =
                stored.ok_or(TimerConfigError::UnresolvedTimezone)?;
            return Ok(ChosenZone {
                timezone_id,
                timezone_label,
            });
        };
        if input.trim().chars().count() > MAX_TIMEZONE_INPUT_CHARS {
            return Err(TimerConfigError::UnresolvedTimezone);
        }
        let resolved = zone::resolve(input).ok_or(TimerConfigError::UnresolvedTimezone)?;
        Ok(ChosenZone {
            timezone_id: resolved.timezone_id,
            timezone_label: Some(resolved.display_label),
        })
    }

    async fn observe_name(
        &self,
        connection: &BusinessConnection,
        settings: TimerSettings,
    ) -> Result<Option<TimerSettings>> {
        let current = current_name(connection);
        if self.names.observe(&connection.id, current.clone()) && settings.base_first_name.is_some()
        {
            return Ok(Some(settings));
        }
        let base = sanitized(&current);
        if base.first_name.is_empty()
            || (settings.base_first_name.as_deref() == Some(base.first_name.as_str())
                && settings.base_last_name == base.last_name)
        {
            return Ok(Some(settings));
        }
        self.deps
            .db
            .timers
            .set_base_name(
                settings.owner_user_id,
                &base.first_name,
                base.last_name.as_deref(),
            )
            .await
    }

    async fn observe_connection(
        &self,
        connection: &BusinessConnection,
    ) -> Result<Option<TimerSettings>> {
        let Some(settings) = self.settings(connection.user.id.0).await? else {
            return Ok(None);
        };
        self.observe_name(connection, settings).await
    }

    async fn on_enabled(
        self: &Arc<Self>,
        connection: &BusinessConnection,
        owner_allowed: bool,
    ) -> Result<()> {
        let _owner = self.owner_locks.hold(connection.user.id.0).await;
        if !self.deps.connections.is_verified(&connection.id) {
            return Ok(());
        }
        let Some(settings) = self
            .observe_connection(connection)
            .await?
            .filter(TimerSettings::is_configured)
        else {
            return Ok(());
        };
        if settings.enabled && owner_allowed {
            self.activate(&[settings.owner_user_id]);
        }
        let current = current_name(connection);
        let base = sanitized(&current);
        if current == base
            || !self
                .deps
                .connections
                .has_right(&connection.id, Right::EditName)
        {
            return Ok(());
        }
        if settings.enabled {
            self.apply(settings.owner_user_id, false).await?;
        } else if !base.first_name.is_empty() {
            self.set_name(&connection.id, base).await?;
        }
        Ok(())
    }

    async fn refresh_base_name(
        &self,
        settings: TimerSettings,
        connection_ids: &[String],
    ) -> Result<Option<TimerSettings>> {
        for connection_id in connection_ids {
            let Some(connection) = self.deps.business.fetch(connection_id).await? else {
                continue;
            };
            return self.observe_name(&connection, settings).await;
        }
        Ok(None)
    }

    async fn apply(&self, owner_user_id: i64, restore_base_name: bool) -> Result<()> {
        let _apply = self.apply_locks.hold(owner_user_id).await;
        if !restore_base_name && !self.is_active(owner_user_id) {
            return Ok(());
        }
        let connection_ids = self.deps.connections.saved_connection_ids(owner_user_id);
        let settings = self.settings(owner_user_id).await?;
        let Some(settings) = settings.filter(|settings| {
            !connection_ids.is_empty()
                && (restore_base_name || (settings.enabled && settings.is_configured()))
        }) else {
            self.deactivate(owner_user_id);
            return Ok(());
        };
        let restore =
            restore_base_name || !self.deps.policy.owner_may_receive(owner_user_id).await?;
        let Some(settings) = self
            .refresh_base_name(settings, &connection_ids)
            .await?
            .filter(|settings| settings.base_first_name.is_some())
        else {
            return Ok(());
        };
        let expected = if restore {
            timer_name::sanitize_base_name(
                settings.base_first_name.as_deref().unwrap_or_default(),
                settings.base_last_name.as_deref(),
            )
        } else if let Some(name) = rendered_name(&settings) {
            name
        } else {
            tracing::warn!("Timer of {owner_user_id} has an unusable timezone");
            return Ok(());
        };
        let expected = &expected;
        stream::iter(connection_ids)
            .for_each_concurrent(PARALLELISM, |id| async move {
                if self.deps.connections.owner_of(&id) == Some(owner_user_id)
                    && let Err(error) = self.apply_to_connection(&id, expected).await
                {
                    tracing::warn!(
                        "Timer name apply failed for a connection of {owner_user_id}: {error}"
                    );
                }
            })
            .await;
        Ok(())
    }

    async fn apply_to_connection(&self, connection_id: &str, expected: &NameParts) -> Result<()> {
        if !self
            .deps
            .business
            .has_fresh_right(connection_id, Right::EditName)
            .await?
        {
            return Ok(());
        }
        let _name = self.name_locks.hold(connection_id.to_owned()).await;
        if self.names.is_shown(connection_id, expected) {
            return Ok(());
        }
        self.set_name(connection_id, expected.clone()).await
    }

    async fn set_name(&self, connection_id: &str, name: NameParts) -> Result<()> {
        let mut request = self
            .deps
            .bot
            .set_business_account_name(connection_id, name.first_name.as_str());
        if let Some(last_name) = name.last_name.as_deref() {
            request = request.last_name(last_name);
        }
        match request.await {
            Ok(_) => {
                self.names.applied(connection_id, name);
                Ok(())
            }
            Err(error) if error.is_business_connection_invalid() => {
                self.deps.business.unregister(connection_id).await?;
                Ok(())
            }
            Err(error) => {
                if self.names.is_new_failure(connection_id, error.to_string()) {
                    tracing::warn!(
                        "Failed to apply timer name in {}: {error}",
                        log_tail(Some(connection_id))
                    );
                }
                Ok(())
            }
        }
    }

    pub(crate) fn deactivate(&self, owner_user_id: i64) {
        let mut active = self.active();
        active.remove(&owner_user_id);
        if active.is_empty() {
            self.deps.tasks.cancel(SCHEDULER_TASK);
        }
    }

    pub async fn restore(self: &Arc<Self>) -> Result<()> {
        let owners: Vec<i64> = self
            .deps
            .db
            .timers
            .enabled()
            .await?
            .into_iter()
            .map(|settings| settings.owner_user_id)
            .collect();
        if owners.is_empty() {
            return Ok(());
        }
        self.activate(&owners);
        self.refresh(owners).await;
        Ok(())
    }

    fn activate(self: &Arc<Self>, owners: &[i64]) {
        let mut active = self.active();
        active.extend(owners);
        let timer = Arc::clone(self);
        self.deps.tasks.ensure(SCHEDULER_TASK, async move {
            timer.schedule().await;
            Ok(())
        });
    }

    async fn schedule(&self) {
        loop {
            tokio::time::sleep(delay_to_next_minute()).await;
            let owners: Vec<i64> = self.active().iter().copied().collect();
            self.refresh(owners).await;
        }
    }

    async fn refresh(&self, owners: Vec<i64>) {
        stream::iter(owners)
            .for_each_concurrent(PARALLELISM, |owner_user_id| async move {
                if let Err(error) = self.apply(owner_user_id, false).await {
                    tracing::error!("Timer refresh failed for {owner_user_id}: {error}");
                }
            })
            .await;
    }
}

impl ConnectionListener for TimerService {
    fn notify<'a>(self: Arc<Self>, event: ConnectionEvent<'a>) -> ListenerFuture<'a> {
        Box::pin(async move {
            match event {
                ConnectionEvent::Refreshed(connection) => {
                    self.observe_connection(connection).await.map(drop)
                }
                ConnectionEvent::Enabled {
                    connection,
                    owner_allowed,
                } => self.on_enabled(connection, owner_allowed).await,
                ConnectionEvent::Forgotten { connection_id } => {
                    self.names.forget(connection_id);
                    Ok(())
                }
                ConnectionEvent::OwnerDisconnected { owner_user_id } => {
                    self.deactivate(owner_user_id);
                    Ok(())
                }
                ConnectionEvent::Disabling { .. } => Ok(()),
            }
        })
    }
}
