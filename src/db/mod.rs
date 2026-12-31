mod accounts;
mod auto_responder;
mod bans;
mod cards;
mod commands;
mod connections;
mod maintenance;
mod owner_blocks;
mod settings;
mod sticker_cleaner;
mod timers;
mod users;

use tarant::{Client, ConnectOptions};

pub use accounts::{AccountRepository, AuthorizedAccount};
pub use auto_responder::{AutoResponderRepository, ChatMark, ResponderDraft};
pub use bans::BanRepository;
pub use cards::{CardRepository, CardSchedule, NewCard};
pub use commands::CommandRepository;
pub use connections::ConnectionRepository;
pub use maintenance::{MaintenanceRepository, RetentionCutoffs};
pub use owner_blocks::OwnerBlockRepository;
pub use settings::SettingsRepository;
pub use sticker_cleaner::StickerCleanerRepository;
pub use timers::{TimerChoice, TimerRepository};
pub use users::UserRepository;

use crate::config;
use crate::error::Result;

pub struct Database {
    pub settings: SettingsRepository,
    pub users: UserRepository,
    pub bans: BanRepository,
    pub commands: CommandRepository,
    pub auto_responder: AutoResponderRepository,
    pub timers: TimerRepository,
    pub accounts: AccountRepository,
    pub owner_blocks: OwnerBlockRepository,
    pub sticker_cleaner: StickerCleanerRepository,
    pub cards: CardRepository,
    pub connections: ConnectionRepository,
    pub maintenance: MaintenanceRepository,
    client: Client,
}

impl Database {
    pub async fn connect() -> Result<Self> {
        let options = ConnectOptions::new(config::TARANTOOL_ADDRESS)
            .user(config::TARANTOOL_USER)
            .password(config::get().tarantool_password.as_str());
        let client = Client::with_options(options).await?;
        client.ping().await?;
        Ok(Self::over(client))
    }

    pub(crate) fn over(client: Client) -> Self {
        Self {
            settings: SettingsRepository::new(&client),
            users: UserRepository::new(&client),
            bans: BanRepository::new(&client),
            commands: CommandRepository::new(&client),
            auto_responder: AutoResponderRepository::new(&client),
            timers: TimerRepository::new(&client),
            accounts: AccountRepository::new(&client),
            owner_blocks: OwnerBlockRepository::new(&client),
            sticker_cleaner: StickerCleanerRepository::new(&client),
            cards: CardRepository::new(&client),
            connections: ConnectionRepository::new(&client),
            maintenance: MaintenanceRepository::new(&client),
            client,
        }
    }

    pub async fn close(&self) {
        self.client.close().await;
    }
}
