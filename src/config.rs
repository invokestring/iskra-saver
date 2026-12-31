use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use url::Url;

use crate::error::{Error, Result};
use crate::util::time::{days, hours};

pub const TARANTOOL_ADDRESS: &str = "127.0.0.1:3301";
pub const TARANTOOL_USER: &str = "iskra";

pub const PRANK_STEP_DELAY: Duration = Duration::from_secs(1);
pub const ONLINER_PING_INTERVAL: Duration = Duration::from_secs(55);
pub const ONLINER_REACTIVE_DELAY: Duration = Duration::from_secs(1);
pub const ONLINER_DEVICE_MODEL: &str = "iPhone 17 Pro Max";
pub const ONLINER_SYSTEM_VERSION: &str = "26.4";
pub const ONLINER_APP_VERSION: &str = "12.7.1";
pub const ONLINER_LANG_CODE: &str = "en";
pub const ONLINER_SYSTEM_LANG_CODE: &str = "en-US";

pub const UPDATE_CONCURRENCY: usize = 32;
pub const HANDLER_DRAIN_TIMEOUT: Duration = Duration::from_secs(10);
pub const SHUTDOWN_GRACE: Duration = Duration::from_secs(25);
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(90);
pub const REQUESTS_PER_SECOND: u32 = 25;
pub const MESSAGE_CACHE_CAPACITY: usize = 10_000;

pub const LOG_FILE_BYTES: usize = 2 * 1024 * 1024;
pub const LOG_FILE_COUNT: usize = 3;

pub const RETENTION_SWEEP_INTERVAL: Duration = hours(1);
pub const COMMAND_INVOCATION_RETENTION: Duration = days(2);
pub const AUTO_RESPONDER_CHAT_RETENTION: Duration = days(30);

#[derive(Debug, Clone)]
pub struct Paths {
    pub data_dir: PathBuf,
    pub assets_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub tools_dir: PathBuf,
}

impl Paths {
    pub fn under(root: &Path) -> Self {
        let data_dir = root.join("data");
        Self {
            logs_dir: data_dir.join("logs"),
            data_dir,
            assets_dir: root.join("assets"),
            tools_dir: root.join("tools"),
        }
    }

    pub fn subscription_gif(&self) -> PathBuf {
        self.assets_dir.join("subscribe.gif")
    }

    pub fn banner_assets_dir(&self) -> PathBuf {
        self.assets_dir.join("banner")
    }

    pub fn rendered_banner_dir(&self) -> PathBuf {
        self.data_dir.join("banners")
    }
}

pub struct Config {
    pub bot_token: String,
    pub tarantool_password: String,
    pub admin_id: i64,
    pub channel_username: String,
    pub channel_url: String,
    pub support_url: String,
    pub miniapp_url: Option<String>,
    pub onliner: Option<(i32, String)>,
}

static CONFIG: OnceLock<Config> = OnceLock::new();

pub fn init(root: &Path) -> Result<()> {
    let env = |key: &str| std::env::var(key).ok();
    let config = match File::open(root.join(".env")) {
        Ok(file) => Config::read(file, env)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Config::read(io::empty(), env)?,
        Err(e) => return Err(Error::invalid(format!("cannot open .env: {e}"))),
    };
    CONFIG
        .set(config)
        .map_err(|_| Error::invalid("configuration already initialized"))
}

pub fn get() -> &'static Config {
    CONFIG.get().expect("configuration loaded at startup")
}

impl Config {
    fn read(file: impl Read, env: impl Fn(&str) -> Option<String>) -> Result<Self> {
        let mut values: HashMap<_, _> = dotenvy::from_read_iter(file)
            .collect::<Result<_, _>>()
            .map_err(|_| Error::invalid("cannot parse .env"))?;
        let mut value = |name: &str| {
            env(name)
                .or_else(|| values.remove(name))
                .filter(|s| !s.trim().is_empty())
        };
        let mut required =
            |name: &str| value(name).ok_or_else(|| Error::invalid(format!("missing {name}")));
        let bot_token = required("ISKRA_BOT_TOKEN")?;
        let tarantool_password = required("ISKRA_TARANTOOL_PASSWORD")?;
        let admin_id = required("ISKRA_ADMIN_ID")?
            .parse::<i64>()
            .ok()
            .filter(|id| (1..1i64 << 52).contains(id))
            .ok_or_else(|| Error::invalid("invalid ISKRA_ADMIN_ID"))?;
        let channel = required("ISKRA_REQUIRED_CHANNEL_USERNAME")?;
        let name = channel.strip_prefix('@').unwrap_or(&channel);
        if !(1..=32).contains(&name.len())
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(Error::invalid("invalid ISKRA_REQUIRED_CHANNEL_USERNAME"));
        }
        let support_url = https_url(&required("ISKRA_SUPPORT_URL")?, "ISKRA_SUPPORT_URL")?;
        let miniapp_url = value("ISKRA_MINIAPP_URL")
            .map(|raw| {
                let url = https_url(&raw, "ISKRA_MINIAPP_URL")?;
                if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
                    return Err(Error::invalid("ISKRA_MINIAPP_URL must be an HTTPS origin"));
                }
                Ok(url.into())
            })
            .transpose()?;
        let onliner = match (
            value("ISKRA_ONLINER_API_ID"),
            value("ISKRA_ONLINER_API_HASH"),
        ) {
            (None, None) => None,
            (Some(id), Some(hash)) => {
                let id = id
                    .parse::<i32>()
                    .ok()
                    .filter(|id| *id > 0)
                    .ok_or_else(|| Error::invalid("invalid ISKRA_ONLINER_API_ID"))?;
                Some((id, hash))
            }
            _ => {
                return Err(Error::invalid(
                    "set ISKRA_ONLINER_API_ID and ISKRA_ONLINER_API_HASH together",
                ));
            }
        };
        Ok(Self {
            bot_token,
            tarantool_password,
            admin_id,
            channel_username: format!("@{name}"),
            channel_url: format!("https://t.me/{name}"),
            support_url: support_url.into(),
            miniapp_url,
            onliner,
        })
    }
}

fn https_url(value: &str, name: &str) -> Result<Url> {
    Url::parse(value)
        .ok()
        .filter(|url| {
            url.scheme() == "https"
                && url.has_host()
                && url.username().is_empty()
                && url.password().is_none()
        })
        .ok_or_else(|| Error::invalid(format!("{name} must be an HTTPS URL")))
}

#[cfg(test)]
const TEST_ENV: &str = "\
ISKRA_BOT_TOKEN=test-only
ISKRA_ADMIN_ID=9000001
ISKRA_REQUIRED_CHANNEL_USERNAME=@test_channel
ISKRA_SUPPORT_URL=https://test.invalid/support
ISKRA_TARANTOOL_PASSWORD='test password'
";

#[cfg(test)]
pub fn init_for_tests() {
    CONFIG.get_or_init(|| Config::read(TEST_ENV.as_bytes(), |_| None).unwrap());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_overrides_file_and_empty_options_disable_features() {
        let file =
            format!("{TEST_ENV}ISKRA_MINIAPP_URL=https://old.invalid\nISKRA_ONLINER_API_ID=\n");
        let config = Config::read(file.as_bytes(), |key| match key {
            "ISKRA_ADMIN_ID" => Some("42".into()),
            "ISKRA_MINIAPP_URL" => Some(String::new()),
            _ => None,
        })
        .unwrap();
        assert_eq!(config.admin_id, 42);
        assert_eq!(config.tarantool_password, "test password");
        assert_eq!(config.channel_url, "https://t.me/test_channel");
        assert!(config.miniapp_url.is_none());
        assert!(config.onliner.is_none());
    }

    #[test]
    fn accepts_environment_only_and_normalizes_links() {
        let config = Config::read(io::empty(), |key| {
            let value = match key {
                "ISKRA_BOT_TOKEN" | "ISKRA_TARANTOOL_PASSWORD" => "test-only",
                "ISKRA_ADMIN_ID" => "42",
                "ISKRA_REQUIRED_CHANNEL_USERNAME" => "channel",
                "ISKRA_SUPPORT_URL" => "https://example.org/support",
                "ISKRA_MINIAPP_URL" => "https://app.example.org",
                "ISKRA_ONLINER_API_ID" => "123",
                "ISKRA_ONLINER_API_HASH" => "test-only",
                _ => return None,
            };
            Some(value.into())
        })
        .unwrap();
        assert_eq!(config.channel_username, "@channel");
        assert_eq!(
            config.miniapp_url.as_deref(),
            Some("https://app.example.org/")
        );
        assert_eq!(config.onliner.unwrap().0, 123);
    }

    #[test]
    fn rejects_invalid_or_incomplete_settings_without_disclosing_values() {
        for (name, value) in [
            ("ISKRA_ADMIN_ID", "0"),
            ("ISKRA_ADMIN_ID", "-1"),
            ("ISKRA_ADMIN_ID", "invalid-id"),
            ("ISKRA_BOT_TOKEN", " "),
            ("ISKRA_TARANTOOL_PASSWORD", ""),
            ("ISKRA_REQUIRED_CHANNEL_USERNAME", "bad/channel"),
            ("ISKRA_SUPPORT_URL", "javascript:alert(1)"),
            ("ISKRA_MINIAPP_URL", "http://example.org"),
            ("ISKRA_MINIAPP_URL", "https://example.org/path"),
            ("ISKRA_MINIAPP_URL", "https://secret@example.org"),
            ("ISKRA_ONLINER_API_ID", "123"),
            ("ISKRA_ONLINER_API_HASH", "secret"),
        ] {
            let error = Config::read(TEST_ENV.as_bytes(), |key| {
                (key == name).then(|| value.into())
            })
            .err()
            .expect("invalid configuration");
            let reason = error.to_string();
            assert!(reason.contains(name), "{reason}");
            assert!(!reason.contains("secret"));
        }
        let error = Config::read("NOT VALID=secret".as_bytes(), |_| None)
            .err()
            .unwrap();
        assert_eq!(error.to_string(), "cannot parse .env");
    }
}
