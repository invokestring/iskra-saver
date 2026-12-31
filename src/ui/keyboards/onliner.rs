use paperplane::types::{InlineKeyboardButton, InlineKeyboardMarkup};

use super::{
    LOCK_ICONS, Row, Tone, action, authorize_for_cards, back, cancel, inactive, markup, toggle,
};
use crate::ui::actions::{CardsAction, OnlinerAction, StartAction};
use crate::ui::icons;

pub fn menu(enabled: bool, configured: bool) -> InlineKeyboardMarkup {
    let mut rows: Vec<Row> = Vec::new();
    if configured {
        rows.push(toggle(
            enabled,
            OnlinerAction::Enable,
            OnlinerAction::Disable,
            &LOCK_ICONS,
        ));
    }
    let label = if configured {
        "Войти заново"
    } else {
        "Подключить аккаунт"
    };
    rows.push(vec![action(
        label,
        OnlinerAction::Setup,
        Some(icons::SETTINGS),
        Tone::Primary,
    )]);
    rows.push(back(StartAction::Features));
    markup(rows)
}

pub fn setup_cancel() -> InlineKeyboardMarkup {
    markup([cancel(OnlinerAction::Cancel)])
}

fn digit(value: char) -> InlineKeyboardButton {
    action(
        &value.to_string(),
        OnlinerAction::CodeDigit(value),
        None,
        Tone::Plain,
    )
}

fn digit_row(values: [char; 3]) -> Row {
    values.into_iter().map(digit).collect()
}

pub fn code(entered: usize, expected: usize) -> InlineKeyboardMarkup {
    let submit = if entered >= expected {
        action(
            "Готово",
            OnlinerAction::CodeSubmit,
            Some(icons::CHECK),
            Tone::Success,
        )
    } else {
        inactive("Готово", icons::CHECK)
    };
    markup([
        digit_row(['1', '2', '3']),
        digit_row(['4', '5', '6']),
        digit_row(['7', '8', '9']),
        vec![
            action("⌫", OnlinerAction::CodeBackspace, None, Tone::Plain),
            digit('0'),
            submit,
        ],
        vec![action(
            "Очистить",
            OnlinerAction::CodeClear,
            Some(icons::HIDDEN),
            Tone::Plain,
        )],
        cancel(OnlinerAction::Cancel),
    ])
}

pub fn cards_account_required() -> InlineKeyboardMarkup {
    markup([authorize_for_cards(), back(CardsAction::Menu)])
}
