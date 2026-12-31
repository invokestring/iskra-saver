use tarant::{Client, Iter, Space, Update};

use crate::error::{Error, Result};
use crate::models::timer::TimerSettings;
use crate::util::time::Timestamp;

pub struct TimerRepository {
    space: Space<TimerSettings>,
}

pub struct TimerChoice<'a> {
    pub timezone_id: &'a str,
    pub timezone_label: Option<&'a str>,
    pub format_key: &'a str,
    pub position_key: &'a str,
}

impl TimerRepository {
    pub(super) fn new(client: &Client) -> Self {
        Self {
            space: client.space("timers"),
        }
    }

    pub async fn get(&self, owner_user_id: i64) -> Result<Option<TimerSettings>> {
        Ok(self.space.get(owner_user_id).await?)
    }

    pub async fn save_choice(
        &self,
        owner_user_id: i64,
        choice: TimerChoice<'_>,
    ) -> Result<TimerSettings> {
        let changes = Update::new()
            .set("timezone_id", choice.timezone_id)
            .set("timezone_label", choice.timezone_label)
            .set("format_key", choice.format_key)
            .set("position_key", choice.position_key);
        if let Some(settings) = self.space.update(owner_user_id, changes).await? {
            if settings.configured_at.is_some() {
                return Ok(settings);
            }
            let timestamp = Update::new().set("configured_at", Timestamp::now());
            return self
                .space
                .update(owner_user_id, timestamp)
                .await?
                .ok_or_else(|| Error::invalid("timer removed during configuration"));
        }
        let settings = TimerSettings {
            owner_user_id,
            enabled: false,
            timezone_id: Some(choice.timezone_id.to_owned()),
            timezone_label: choice.timezone_label.map(str::to_owned),
            format_key: Some(choice.format_key.to_owned()),
            position_key: Some(choice.position_key.to_owned()),
            base_first_name: None,
            base_last_name: None,
            configured_at: Some(Timestamp::now()),
        };
        self.space.insert(&settings).await?;
        Ok(settings)
    }

    pub async fn set_enabled(&self, owner_user_id: i64, enabled: bool) -> Result<()> {
        self.space
            .update(owner_user_id, Update::new().set("enabled", enabled))
            .await?;
        Ok(())
    }

    pub async fn set_base_name(
        &self,
        owner_user_id: i64,
        first_name: &str,
        last_name: Option<&str>,
    ) -> Result<Option<TimerSettings>> {
        let ops = Update::new()
            .set("base_first_name", first_name)
            .set("base_last_name", last_name);
        Ok(self.space.update(owner_user_id, ops).await?)
    }

    pub async fn enabled(&self) -> Result<Vec<TimerSettings>> {
        Ok(self
            .space
            .select(())
            .iterator(Iter::All)
            .await?
            .into_iter()
            .filter(|settings| settings.enabled && settings.is_configured())
            .collect())
    }
}
