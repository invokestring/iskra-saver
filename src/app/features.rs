use std::sync::Arc;

use super::core::Core;
use crate::services::account::{AccountDeps, AccountService};
use crate::services::admin_panel::AdminPanel;
use crate::services::auto_responder::AutoResponder;
use crate::services::banners::Banners;
use crate::services::bans::BanService;
use crate::services::broadcast::Broadcaster;
use crate::services::business::BusinessDeletion;
use crate::services::cards::{CardDeps, CardService};
use crate::services::commands::{BusinessCommands, CommandDeps};
use crate::services::inbox::BusinessInbox;
use crate::services::logger::{AttachmentSender, BusinessLogger, LoggerDeps};
use crate::services::sticker_cleaner::StickerCleaner;
use crate::services::timer::{TimerDeps, TimerService};
use crate::services::welcome::PersonalWelcome;

pub struct Features {
    pub banners: Arc<Banners>,
    pub cleaner: Arc<StickerCleaner>,
    pub responder: Arc<AutoResponder>,
    pub inbox: Arc<BusinessInbox>,
    pub timer: Arc<TimerService>,
    pub admin_panel: AdminPanel,
    pub bans: BanService,
    pub broadcaster: Broadcaster,
    pub welcome: PersonalWelcome,
    pub account: Arc<AccountService>,
    pub cards: Arc<CardService>,
}

impl Features {
    pub fn assemble(core: &Core) -> Self {
        let banners = Arc::new(Banners::new(core.bot.clone(), &core.paths));
        let attachments = Arc::new(AttachmentSender::new(
            Arc::clone(&core.delivery),
            Arc::clone(&banners),
        ));
        let logger = Arc::new(BusinessLogger::new(LoggerDeps {
            delivery: Arc::clone(&core.delivery),
            connections: Arc::clone(&core.connections),
            messages: Arc::clone(&core.messages),
            business: Arc::clone(&core.business),
            policy: Arc::clone(&core.policy),
            zones: Arc::clone(&core.zones),
            profiles: Arc::clone(&core.profiles),
            access: Arc::clone(&core.access),
            attachments: Arc::clone(&attachments),
        }));
        let deletion = Arc::new(BusinessDeletion::new(
            core.bot.clone(),
            Arc::clone(&core.connections),
            Arc::clone(&core.messages),
            Arc::clone(&core.tasks),
        ));
        let commands = Arc::new(BusinessCommands::new(CommandDeps {
            db: Arc::clone(&core.db),
            delivery: Arc::clone(&core.delivery),
            connections: Arc::clone(&core.connections),
            messages: Arc::clone(&core.messages),
            business: Arc::clone(&core.business),
            policy: Arc::clone(&core.policy),
            profiles: Arc::clone(&core.profiles),
            notifier: Arc::clone(&core.notifier),
            deletion: Arc::clone(&deletion),
            tasks: Arc::clone(&core.tasks),
        }));
        core.business.subscribe(&commands);
        let cleaner = Arc::new(StickerCleaner::new(
            Arc::clone(&core.db),
            Arc::clone(&core.connections),
            Arc::clone(&core.policy),
            Arc::clone(&deletion),
        ));
        let responder = Arc::new(AutoResponder::new(
            Arc::clone(&core.db),
            Arc::clone(&core.business),
            Arc::clone(&core.connections),
            Arc::clone(&core.messages),
            core.bot.clone(),
        ));
        let inbox = Arc::new(BusinessInbox {
            logger: Arc::clone(&logger),
            commands: Arc::clone(&commands),
            cleaner: Arc::clone(&cleaner),
            responder: Arc::clone(&responder),
            policy: Arc::clone(&core.policy),
        });
        let timer = Arc::new(TimerService::new(TimerDeps {
            bot: core.bot.clone(),
            db: Arc::clone(&core.db),
            connections: Arc::clone(&core.connections),
            business: Arc::clone(&core.business),
            policy: Arc::clone(&core.policy),
            zones: Arc::clone(&core.zones),
            tasks: Arc::clone(&core.tasks),
        }));
        core.business.subscribe(&timer);
        let welcome = PersonalWelcome::new(core.bot.clone(), Arc::clone(&banners));
        let account = Arc::new(AccountService::new(AccountDeps {
            db: Arc::clone(&core.db),
            policy: Arc::clone(&core.policy),
            tasks: Arc::clone(&core.tasks),
        }));
        let cards = Arc::new(CardService::new(CardDeps {
            db: Arc::clone(&core.db),
            messages: Arc::clone(&core.messages),
            account: Arc::clone(&account),
            policy: Arc::clone(&core.policy),
            delivery: Arc::clone(&core.delivery),
            zones: Arc::clone(&core.zones),
            tasks: Arc::clone(&core.tasks),
        }));
        Self {
            banners,
            cleaner,
            responder,
            inbox,
            timer,
            admin_panel: AdminPanel {
                db: Arc::clone(&core.db),
                connections: Arc::clone(&core.connections),
                zones: Arc::clone(&core.zones),
                delivery: Arc::clone(&core.delivery),
            },
            bans: BanService {
                db: Arc::clone(&core.db),
                access: Arc::clone(&core.access),
            },
            broadcaster: Broadcaster {
                bot: core.bot.clone(),
                db: Arc::clone(&core.db),
                reachability: Arc::clone(&core.reachability),
            },
            welcome,
            account,
            cards,
        }
    }
}
