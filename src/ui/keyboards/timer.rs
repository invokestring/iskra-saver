use paperplane::types::InlineKeyboardMarkup;

use super::{ToggleIcons, Tone, action, back, markup, toggle};
use crate::ui::actions::{StartAction, TimerAction};
use crate::ui::icons;
use crate::util::timer_name::{FORMAT_KEYS, POSITION_KEYS, TimerFormat};

const TIMER_ICONS: ToggleIcons = ToggleIcons {
    on: icons::TIMER_ON,
    off: icons::TIMER_OFF,
};

pub fn menu(enabled: bool) -> InlineKeyboardMarkup {
    markup([
        toggle(
            enabled,
            TimerAction::Enable,
            TimerAction::Disable,
            &TIMER_ICONS,
        ),
        vec![action(
            "Настроить",
            TimerAction::Setup,
            Some(icons::TIMER_SETUP),
            Tone::Primary,
        )],
        back(StartAction::Features),
    ])
}

pub fn formats() -> InlineKeyboardMarkup {
    markup(FORMAT_KEYS.into_iter().map(|row| {
        row.into_iter()
            .map(|format| {
                action(
                    format.label(),
                    TimerAction::Format(format),
                    Some(icons::TIMER),
                    Tone::Plain,
                )
            })
            .collect()
    }))
}

pub fn positions(format: TimerFormat) -> InlineKeyboardMarkup {
    markup(POSITION_KEYS.into_iter().map(|position| {
        vec![action(
            &position.label(format),
            TimerAction::Position(position),
            Some(icons::TIMER),
            Tone::Plain,
        )]
    }))
}

pub fn after_setup() -> InlineKeyboardMarkup {
    markup([toggle(
        false,
        TimerAction::Enable,
        TimerAction::Disable,
        &TIMER_ICONS,
    )])
}
