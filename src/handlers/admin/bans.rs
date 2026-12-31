use paperplane::types::Message;

use super::screen::Screen;
use crate::error::Result;
use crate::handlers::states::AdminForm;
use crate::services::bans::{BanError, BanLength, parse_ban_length};
use crate::ui::actions::BanTerm;
use crate::ui::admin_texts as texts;
use crate::ui::keyboards;

fn trimmed(text: Option<&str>) -> Option<String> {
    text.map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

pub async fn receive_target(screen: &Screen<'_>, message: &Message) -> Result<()> {
    let target = message.text.clone().unwrap_or_default();
    screen
        .form
        .update(move |draft| draft.ban_target = Some(target))
        .await?;
    screen
        .ask(
            AdminForm::BanReason,
            texts::BAN_REASON_PROMPT,
            Some(keyboards::admin::back_to_panel()),
        )
        .await
}

pub async fn receive_reason(screen: &Screen<'_>, message: &Message) -> Result<()> {
    let reason = trimmed(message.text.as_deref());
    screen
        .form
        .update(move |draft| draft.ban_reason = reason)
        .await?;
    screen
        .ask(
            AdminForm::BanDuration,
            texts::BAN_DURATION_PROMPT,
            Some(keyboards::admin::ban_terms()),
        )
        .await
}

pub async fn receive_typed_duration(screen: &Screen<'_>, message: &Message) -> Result<()> {
    let raw = message.text.as_deref().unwrap_or_default();
    match parse_ban_length(raw) {
        Ok(length) => finalize(screen, length, raw.trim()).await,
        Err(_) => screen
            .send(texts::BAN_DURATION_INVALID, None)
            .await
            .map(drop),
    }
}

pub async fn receive_chosen_term(screen: &Screen<'_>, term: BanTerm) -> Result<()> {
    let length = match term {
        BanTerm::Forever => BanLength::Forever,
        BanTerm::Days(count) => BanLength::Days(count.into()),
    };
    finalize(screen, length, term.label()).await
}

async fn finalize(screen: &Screen<'_>, length: BanLength, label: &str) -> Result<()> {
    let draft = screen.form.data().await?;
    let target = trimmed(draft.ban_target.as_deref()).unwrap_or_default();
    let reason = draft.ban_reason.as_deref();
    match screen.app.features.bans.ban(&target, reason, length).await {
        Ok(()) => {}
        Err(BanError::Target(_)) => {
            return screen
                .ask(
                    AdminForm::BanTarget,
                    texts::BAN_TARGET_PROMPT,
                    Some(keyboards::admin::back_to_panel()),
                )
                .await;
        }
        Err(BanError::Storage(error)) => return Err(error),
    }
    screen.form.clear().await?;
    let label = if length == BanLength::Forever {
        BanTerm::Forever.label()
    } else {
        label
    };
    screen
        .send_with_back(&texts::ban_result(&target, reason, label))
        .await
}

pub async fn receive_unban_target(screen: &Screen<'_>, message: &Message) -> Result<()> {
    let target = message
        .text
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_owned();
    let was_banned = match screen.app.features.bans.unban(&target).await {
        Ok(was_banned) => was_banned,
        Err(BanError::Target(_)) => return screen.send_with_back(texts::UNBAN_TARGET_PROMPT).await,
        Err(BanError::Storage(error)) => return Err(error),
    };
    screen.form.clear().await?;
    screen
        .send_with_back(&texts::unban_result(&target, was_banned))
        .await
}
