use std::fmt::Write;
use std::time::Duration;

use crate::models::cards::CardTarget;
use crate::ui::texts;
use crate::util::{card_cooldown, html};

pub const IMMEDIATE_ATTEMPT: &str = "сразу";

pub fn menu_text(targets: &[CardTarget], authorized: bool) -> String {
    let mut body = texts::CARDS_MENU_TEXT.to_owned();
    body.push_str("\n\n");
    if targets.is_empty() {
        body.push_str(texts::CARDS_EMPTY_TEXT);
    } else {
        body.push_str("<blockquote>");
        for (index, target) in targets.iter().enumerate() {
            if index > 0 {
                body.push('\n');
            }
            write!(
                body,
                "<b>{}</b> — <code>{}</code> · {}",
                html::quote(target.label()),
                html::quote(&target.command),
                texts::status(target.enabled)
            )
            .unwrap();
        }
        body.push_str("</blockquote>");
    }
    if !authorized {
        body.push_str(texts::ACCOUNT_NOT_AUTHORIZED_NOTE);
    }
    body
}

pub fn item_text(target: &CardTarget, next_attempt_html: &str) -> String {
    let mut text = format!(
        "{} <b>{}</b>\n\n<blockquote>Адрес: <code>{}</code>\nКоманда: <code>{}</code>\nЗапасной интервал: <b>{}</b>\nСтатус: <b>{}</b>\nСледующая попытка: <b>{next_attempt_html}</b></blockquote>",
        texts::EMOJI_CARD,
        html::quote(target.label()),
        html::quote(&target.chat_ref),
        html::quote(&target.command),
        card_cooldown::describe(Duration::from_secs(target.interval_seconds)),
        texts::status(target.enabled),
    );
    if let Some(result) = target
        .last_result
        .as_deref()
        .filter(|result| !result.is_empty())
    {
        write!(
            text,
            "\n\n<blockquote expandable>{} Последний ответ:\n{}</blockquote>",
            texts::EMOJI_DATE,
            html::quote(result)
        )
        .unwrap();
    }
    text
}

pub fn detected_text(command: &str) -> String {
    format!(
        "{}\n\n<blockquote>Команда: <code>{}</code></blockquote>\n\n{}",
        texts::CARDS_DETECTED_TEXT,
        html::quote(command),
        texts::CARDS_SETUP_INTERVAL_TEXT
    )
}
