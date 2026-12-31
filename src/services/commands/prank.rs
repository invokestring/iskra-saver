use std::sync::Arc;
use std::time::Duration;

use paperplane::Bot;
use paperplane::types::ChatId;

use crate::config::PRANK_STEP_DELAY;
use crate::db::Database;
use crate::error::{Result, TelegramFailure};
use crate::runtime::tasks::TaskSupervisor;
use crate::services::business::BusinessHub;
use crate::util::text::log_tail;
use crate::util::time::{Timestamp, hours};

pub const PRANK_COMMAND: &str = "$zaebu";
const DAILY_LIMIT: usize = 5;
const LIMIT_WINDOW: Duration = hours(24);
const LAST_NUMBER: u32 = 67;
const RETRY_MARGIN: Duration = Duration::from_millis(200);
const MAX_ACTIVE: usize = 10;
const MAX_DURATION: Duration = Duration::from_secs(3_600);
const TASK_PREFIX: &str = "prank:";
const FAILED_TEXT: &str = "<tg-emoji emoji-id=\"5447621159719827951\">🔔</tg-emoji> Не получилось запустить <b>$zaebu</b>: Telegram не дал отредактировать сообщение. Попытка не засчитана в лимит.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrankStart {
    Stopped,
    Started,
    Busy,
    LimitReached,
}

struct Quota {
    user_id: i64,
    used_at: Timestamp,
}

struct PrankTarget {
    connection_id: String,
    chat_id: i64,
    message_id: i64,
}

pub struct Pranks {
    bot: Bot,
    db: Arc<Database>,
    business: Arc<BusinessHub>,
    tasks: Arc<TaskSupervisor>,
}

fn task_name(connection_id: &str, chat_id: i64) -> String {
    format!("{TASK_PREFIX}{connection_id}:{chat_id}")
}

impl Pranks {
    pub fn new(
        bot: Bot,
        db: Arc<Database>,
        business: Arc<BusinessHub>,
        tasks: Arc<TaskSupervisor>,
    ) -> Self {
        Self {
            bot,
            db,
            business,
            tasks,
        }
    }

    pub fn stop(&self, connection_id: &str, chat_id: i64) {
        self.tasks.cancel(&task_name(connection_id, chat_id));
    }

    pub fn stop_connection(&self, connection_id: &str) {
        self.tasks
            .cancel_prefix(&format!("{TASK_PREFIX}{connection_id}:"));
    }

    pub async fn toggle(
        self: &Arc<Self>,
        user_id: i64,
        connection_id: &str,
        chat_id: i64,
        message_id: i64,
    ) -> Result<PrankStart> {
        let name = task_name(connection_id, chat_id);
        if self.tasks.is_running(&name) {
            self.tasks.cancel(&name);
            return Ok(PrankStart::Stopped);
        }
        if self.tasks.running_with_prefix(TASK_PREFIX) >= MAX_ACTIVE {
            return Ok(PrankStart::Busy);
        }
        let Some(quota) = self.take_quota(user_id).await? else {
            return Ok(PrankStart::LimitReached);
        };
        let pranks = Arc::clone(self);
        let target = PrankTarget {
            connection_id: connection_id.to_owned(),
            chat_id,
            message_id,
        };
        self.tasks
            .replace(&name, async move { pranks.run(&target, quota).await });
        Ok(PrankStart::Started)
    }

    async fn take_quota(&self, user_id: i64) -> Result<Option<Quota>> {
        let now = Timestamp::now();
        let used = self
            .db
            .commands
            .count_recent_invocations(user_id, PRANK_COMMAND, now.minus(LIMIT_WINDOW))
            .await?;
        if used >= DAILY_LIMIT {
            return Ok(None);
        }
        self.db
            .commands
            .add_invocation(user_id, PRANK_COMMAND, now)
            .await?;
        Ok(Some(Quota {
            user_id,
            used_at: now,
        }))
    }

    async fn refund(&self, connection_id: &str, quota: &Quota) -> Result<()> {
        self.db
            .commands
            .delete_invocation(quota.user_id, PRANK_COMMAND, quota.used_at)
            .await?;
        self.business
            .send_connection_message(connection_id, FAILED_TEXT)
            .await
            .map(drop)
    }

    async fn run(&self, target: &PrankTarget, quota: Quota) -> Result<()> {
        match tokio::time::timeout(MAX_DURATION, self.cycle(target, &quota)).await {
            Ok(outcome) => outcome,
            Err(_) => {
                tracing::info!(
                    "Prank loop in {} reached its time limit",
                    log_tail(Some(&target.connection_id))
                );
                Ok(())
            }
        }
    }

    async fn cycle(&self, target: &PrankTarget, quota: &Quota) -> Result<()> {
        let mut edited_once = false;
        for number in (1..=LAST_NUMBER).cycle() {
            if !self.show_number(target, number).await {
                if !edited_once {
                    self.refund(&target.connection_id, quota).await?;
                }
                return Ok(());
            }
            edited_once = true;
            tokio::time::sleep(PRANK_STEP_DELAY).await;
        }
        Ok(())
    }

    async fn show_number(&self, target: &PrankTarget, number: u32) -> bool {
        loop {
            let edited = self
                .bot
                .edit_message_text()
                .chat_id(ChatId(target.chat_id))
                .message_id(target.message_id)
                .text(number.to_string())
                .business_connection_id(&target.connection_id)
                .await;
            match edited {
                Ok(_) => return true,
                Err(error) => match error.retry_after() {
                    Some(wait) => tokio::time::sleep(wait + RETRY_MARGIN).await,
                    None => {
                        tracing::warn!(
                            "Prank loop stopped in {}: {error}",
                            log_tail(Some(&target.connection_id))
                        );
                        return false;
                    }
                },
            }
        }
    }
}
