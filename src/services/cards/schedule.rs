use std::sync::Arc;
use std::time::Duration;

use rand::Rng;

use super::{CardService, lock, rules};
use crate::db::CardSchedule;
use crate::error::Result;
use crate::models::cards::CardTarget;
use crate::mtproto::{CommandResult, ReplyFilter};
use crate::runtime::tasks::run_periodically;
use crate::telegram::delivery::{Outgoing, Target};
use crate::ui::format::TimeStyle;
use crate::ui::texts;
use crate::util::card_cooldown;
use crate::util::html;
use crate::util::time::Timestamp;

const SCHEDULER_TASK: &str = "card-scheduler";
const SCAN_INTERVAL: Duration = Duration::from_secs(15);
const REPLY_TIMEOUT: Duration = Duration::from_secs(25);
const FAILURE_BACKOFF: Duration = Duration::from_secs(300);
const JITTER_SECONDS: u64 = 45;
const SCHEDULE_MARGIN: Duration = Duration::from_secs(5);
const NO_ACCESS_RESULT: &str = "пропущено: нет доступа к боту";
const NO_REPLY_RESULT: &str = "нет ответа";
const FAILED_RESULT: &str = "ошибка отправки команды";
const CLAIMED_RESULT: &str = "карточка получена";
const WAIT_RESULT: &str = "ожидание следующей попытки";
const RECEIVED_RESULT: &str = "ответ получен";

pub(super) fn public_status(result: &str) -> bool {
    matches!(
        result,
        NO_ACCESS_RESULT
            | NO_REPLY_RESULT
            | FAILED_RESULT
            | CLAIMED_RESULT
            | WAIT_RESULT
            | RECEIVED_RESULT
    )
}

impl CardService {
    pub(super) fn ensure_scheduler(self: &Arc<Self>) {
        let cards = Arc::clone(self);
        self.tasks.ensure(SCHEDULER_TASK, async move {
            tracing::info!("Card scheduler started");
            run_periodically(SCHEDULER_TASK, SCAN_INTERVAL, SCAN_INTERVAL, || {
                cards.poll_due_targets()
            })
            .await
        });
    }

    async fn poll_due_targets(self: &Arc<Self>) -> Result<()> {
        for target in self.claim_due_targets(Timestamp::now()).await? {
            let cards = Arc::clone(self);
            self.tasks.spawn(
                "card-claim",
                async move { cards.attempt_guarded(target).await },
            );
        }
        Ok(())
    }

    async fn claim_due_targets(&self, now: Timestamp) -> Result<Vec<CardTarget>> {
        let _creation = self.creation.lock().await;
        let enabled = self.db.cards.enabled().await?;
        let mut in_flight = lock(&self.in_flight);
        let due: Vec<CardTarget> = enabled
            .into_iter()
            .filter(|target| target.next_attempt_at.is_none_or(|next| next <= now))
            .filter(|target| {
                self.account.is_running(target.owner_user_id) && !in_flight.contains(&target.id)
            })
            .collect();
        in_flight.extend(due.iter().map(|target| target.id));
        Ok(due)
    }

    async fn attempt_guarded(&self, target: CardTarget) -> Result<()> {
        let outcome = match self.attempts.acquire().await {
            Ok(_permit) => self.attempt(&target).await,
            Err(_) => Ok(()),
        };
        lock(&self.in_flight).remove(&target.id);
        outcome
    }

    async fn attempt(&self, target: &CardTarget) -> Result<()> {
        let now = Timestamp::now();
        if !self.policy.owner_may_receive(target.owner_user_id).await? {
            return self.postpone(target, now, NO_ACCESS_RESULT).await;
        }
        let Some(live) = self.account.live(target.owner_user_id) else {
            return Ok(());
        };
        let accept: ReplyFilter = Arc::new(|_| true);
        match live
            .send_command(&target.chat_ref, &target.command, REPLY_TIMEOUT, accept)
            .await
        {
            Ok(result) => self.apply_result(target, &result, now).await,
            Err(error) => {
                tracing::warn!("Card command failed for target {}: {error}", target.id);
                self.postpone(target, now, FAILED_RESULT).await
            }
        }
    }

    async fn postpone(&self, target: &CardTarget, now: Timestamp, result: &str) -> Result<()> {
        let schedule = CardSchedule {
            next_attempt_at: Some(now.plus(FAILURE_BACKOFF)),
            last_attempt_at: Some(now),
            last_result: Some(result),
            title: None,
        };
        self.db.cards.update_schedule(target.id, schedule).await?;
        self.messages
            .forget_card_reply(target.owner_user_id, target.id);
        Ok(())
    }

    pub(super) async fn apply_result(
        &self,
        target: &CardTarget,
        result: &CommandResult,
        now: Timestamp,
    ) -> Result<()> {
        let reply = result.reply_text.as_deref();
        let parsed = reply.map(card_cooldown::parse).unwrap_or_default();
        let wait = parsed
            .wait
            .unwrap_or(Duration::from_secs(target.interval_seconds));
        let jitter = Duration::from_secs(rand::rng().random_range(0..JITTER_SECONDS));
        let next_attempt = now.plus(rules::clamp_interval(wait) + jitter + SCHEDULE_MARGIN);
        let reply = reply.filter(|text| !text.is_empty());
        let status = if parsed.claimed {
            CLAIMED_RESULT
        } else if parsed.wait.is_some() {
            WAIT_RESULT
        } else if reply.is_some() {
            RECEIVED_RESULT
        } else {
            NO_REPLY_RESULT
        };
        let schedule = CardSchedule {
            next_attempt_at: Some(next_attempt),
            last_attempt_at: Some(now),
            last_result: Some(status),
            title: result.chat_title.as_deref(),
        };
        if !self.db.cards.update_schedule(target.id, schedule).await? {
            return Ok(());
        }
        if let Some(reply) = reply {
            let preview = rules::truncate_result(reply);
            let notification = parsed.claimed.then(|| html::quote(&preview));
            self.messages
                .set_card_reply(target.owner_user_id, target.id, now, preview);
            if let Some(quoted_reply) = notification {
                Box::pin(self.notify_owner(target, result, &quoted_reply, next_attempt)).await?;
            }
        } else {
            self.messages
                .forget_card_reply(target.owner_user_id, target.id);
        }
        Ok(())
    }

    async fn notify_owner(
        &self,
        target: &CardTarget,
        result: &CommandResult,
        quoted_reply: &str,
        next_attempt: Timestamp,
    ) -> Result<()> {
        let Some(chat_id) = self
            .db
            .users
            .get(target.owner_user_id)
            .await?
            .and_then(|profile| profile.private_chat_id)
        else {
            return Ok(());
        };
        let title = result.chat_title.as_deref().unwrap_or(&target.chat_ref);
        let when = self
            .zones
            .time_html(
                Some(next_attempt),
                Some(target.owner_user_id),
                TimeStyle::Relative,
            )
            .await;
        let text = format!(
            "{} <b>Карточка получена</b>\n\n<b>{}</b> · команда <code>{}</code>\n<blockquote>{}</blockquote>\n\n{} Следующая попытка: <b>{when}</b>",
            texts::EMOJI_CARD,
            html::quote(title),
            html::quote(&target.command),
            quoted_reply,
            texts::EMOJI_DATE,
        );
        if let Err(error) = self
            .delivery
            .send_html(&Target::chat(chat_id), &text, Outgoing::without_preview())
            .await
        {
            tracing::warn!(
                "Failed to notify owner {} about a card: {error}",
                target.owner_user_id
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::test_app;
    use crate::db::NewCard;

    #[test]
    #[ignore = "requires isolated Tarantool on 127.0.0.1:43318 with test credentials"]
    fn card_reply_privacy() {
        crate::build_runtime().unwrap().block_on(async {
            let (app, server) = test_app(axum::Router::new()).await;
            let owner = rand::random_range(4000000..5000000i64);
            let cards = &app.features.cards;
            let db = &app.core.db;
            let target = db
                .cards
                .create(
                    owner,
                    NewCard {
                        chat_ref: "@iskra_demo_cards_bot",
                        title: None,
                        command: "/card",
                        interval_seconds: 900,
                    },
                )
                .await
                .unwrap()
                .unwrap();
            let now = Timestamp::now();
            let reply = "Через 2 часа. Приватный фрагмент";
            let result = CommandResult {
                chat_title: None,
                reply_text: Some(reply.into()),
            };
            cards.apply_result(&target, &result, now).await.unwrap();
            let stored = db.cards.get(owner, target.id).await.unwrap().unwrap();
            assert_eq!(
                stored.last_result.as_deref(),
                Some("ожидание следующей попытки")
            );
            let delay = stored.next_attempt_at.unwrap().elapsed_since(now).as_secs();
            assert!((7200..7300).contains(&delay));
            assert_eq!(
                cards
                    .get(owner, target.id)
                    .await
                    .unwrap()
                    .unwrap()
                    .last_result
                    .as_deref(),
                Some(reply)
            );
            app.core.messages.clear_owner(owner);
            assert_eq!(
                cards
                    .get(owner, target.id)
                    .await
                    .unwrap()
                    .unwrap()
                    .last_result,
                stored.last_result
            );
            assert!(app.erase_owner(owner).await.unwrap());
            assert!(db.cards.of_owner(owner).await.unwrap().is_empty());
            cards.apply_result(&target, &result, now).await.unwrap();
            assert!(
                app.core
                    .messages
                    .card_reply(owner, target.id, now)
                    .is_none()
            );
            app.shutdown().await;
            db.close().await;
            server.abort();
        });
    }
}
