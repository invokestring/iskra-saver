use paperplane::types::{InlineKeyboardButtonStyle, InlineKeyboardMarkup};

use super::{LOCK_ICONS, Row, Tone, action, back, link, markup, toggle};
use crate::models::auto_responder::ResponderButton;
use crate::ui::actions::{ResponderAction, StartAction};
use crate::ui::icons;

pub fn menu(enabled: bool, configured: bool) -> InlineKeyboardMarkup {
    let setup_label = if configured {
        "Изменить сообщение"
    } else {
        "Настроить"
    };
    let mut rows: Vec<Row> = vec![
        toggle(
            enabled,
            ResponderAction::Enable,
            ResponderAction::Disable,
            &LOCK_ICONS,
        ),
        vec![action(
            setup_label,
            ResponderAction::Setup,
            Some(icons::SETTINGS),
            Tone::Primary,
        )],
    ];
    if configured {
        rows.push(vec![
            action(
                "Предпросмотр",
                ResponderAction::Preview,
                Some(icons::INFO),
                Tone::Plain,
            ),
            action(
                "Кнопки",
                ResponderAction::Buttons,
                Some(icons::ADD_TEXT),
                Tone::Plain,
            ),
        ]);
    }
    rows.push(back(StartAction::Features));
    markup(rows)
}

pub fn skip(step: ResponderAction) -> InlineKeyboardMarkup {
    markup([vec![action(
        "Пропустить",
        step,
        Some(icons::HIDDEN),
        Tone::Plain,
    )]])
}

pub fn preview() -> InlineKeyboardMarkup {
    markup([
        vec![action(
            "Сохранить",
            ResponderAction::Confirm,
            Some(icons::CHECK),
            Tone::Success,
        )],
        vec![action(
            "Отменить",
            ResponderAction::Cancel,
            Some(icons::CROSS),
            Tone::Danger,
        )],
    ])
}

pub fn style_of(key: Option<&str>) -> Option<InlineKeyboardButtonStyle> {
    match key? {
        "primary" => Some(InlineKeyboardButtonStyle::Primary),
        "success" => Some(InlineKeyboardButtonStyle::Success),
        "danger" => Some(InlineKeyboardButtonStyle::Danger),
        _ => None,
    }
}

pub fn reply_buttons(buttons: &[ResponderButton]) -> Option<InlineKeyboardMarkup> {
    let rows: Vec<Row> = buttons
        .iter()
        .filter(|button| !button.text.is_empty() && !button.url.is_empty())
        .map(|button| {
            vec![link(
                &button.text,
                &button.url,
                None,
                style_of(button.style.as_deref()),
            )]
        })
        .collect();
    (!rows.is_empty()).then(|| markup(rows))
}
