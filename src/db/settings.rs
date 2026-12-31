use serde::{Deserialize, Serialize};
use tarant::{Client, Space};

use crate::error::Result;

#[derive(Serialize, Deserialize)]
struct Setting {
    key: String,
    value: String,
}

pub struct SettingsRepository {
    space: Space<Setting>,
}

impl SettingsRepository {
    pub(super) fn new(client: &Client) -> Self {
        Self {
            space: client.space("settings"),
        }
    }

    pub async fn get(&self, key: &str) -> Result<Option<String>> {
        Ok(self.space.get(key).await?.map(|setting| setting.value))
    }

    pub async fn set(&self, key: &str, value: &str) -> Result<()> {
        self.space
            .replace(&Setting {
                key: key.to_owned(),
                value: value.to_owned(),
            })
            .await?;
        Ok(())
    }

    pub async fn flag(&self, key: &str, default: bool) -> Result<bool> {
        Ok(self.get(key).await?.map_or(default, |value| value == "1"))
    }

    pub async fn set_flag(&self, key: &str, value: bool) -> Result<()> {
        self.set(key, if value { "1" } else { "0" }).await
    }
}
