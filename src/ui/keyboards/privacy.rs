use paperplane::types::InlineKeyboardMarkup;

use super::{Tone, action, back, markup};
use crate::ui::actions::{PrivacyAction, StartAction};

pub fn menu(limited: bool) -> InlineKeyboardMarkup {
    let (label, mode) = if limited {
        ("Убрать срок в 24 часа", PrivacyAction::Standard)
    } else {
        ("Ограничить кеш 24 часами", PrivacyAction::Day)
    };
    markup([
        vec![action(label, mode, None, Tone::Plain)],
        vec![action(
            "Очистить мой кеш",
            PrivacyAction::Clear,
            None,
            Tone::Plain,
        )],
        vec![action(
            "Удалить мои данные",
            PrivacyAction::Erase,
            None,
            Tone::Danger,
        )],
        back(StartAction::Home),
    ])
}

pub fn confirm(label: &str) -> InlineKeyboardMarkup {
    markup([
        vec![action(label, PrivacyAction::Confirm, None, Tone::Danger)],
        vec![action("Отмена", PrivacyAction::Menu, None, Tone::Plain)],
    ])
}
