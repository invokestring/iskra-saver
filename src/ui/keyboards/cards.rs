use paperplane::types::InlineKeyboardMarkup;

use super::{
    LOCK_ICONS, Row, Tone, action, authorize_for_cards, back, cancel, markup, status_icon, toggle,
};
use crate::models::cards::CardTarget;
use crate::ui::actions::{CardsAction, StartAction};
use crate::ui::icons;
use crate::util::text::truncate_plain;

const LABEL_LIMIT: usize = 28;

pub fn menu(targets: &[CardTarget], authorized: bool) -> InlineKeyboardMarkup {
    let mut rows: Vec<Row> = targets
        .iter()
        .map(|target| {
            vec![action(
                &truncate_plain(target.label(), LABEL_LIMIT),
                CardsAction::Item(target.id),
                Some(status_icon(target.enabled)),
                Tone::Plain,
            )]
        })
        .collect();
    rows.push(vec![action(
        "Добавить бота",
        CardsAction::Add,
        Some(icons::ADD_TEXT),
        Tone::Primary,
    )]);
    if !authorized {
        rows.push(authorize_for_cards());
    }
    rows.push(back(StartAction::Features));
    markup(rows)
}

pub fn item(target: &CardTarget) -> InlineKeyboardMarkup {
    markup([
        toggle(
            target.enabled,
            CardsAction::Enable(target.id),
            CardsAction::Disable(target.id),
            &LOCK_ICONS,
        ),
        vec![action(
            "Удалить",
            CardsAction::Delete(target.id),
            Some(icons::PERSON_CROSS),
            Tone::Danger,
        )],
        back(CardsAction::Menu),
    ])
}

pub fn setup_cancel() -> InlineKeyboardMarkup {
    markup([cancel(CardsAction::Menu)])
}
