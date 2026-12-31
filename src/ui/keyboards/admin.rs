use paperplane::types::InlineKeyboardMarkup;

use super::{Row, Tone, action, back, markup};
use crate::ui::actions::{AdminAction, BanTerm, BroadcastStyle};
use crate::ui::icons;

pub fn panel() -> InlineKeyboardMarkup {
    markup([
        vec![
            action(
                "Блокировки",
                AdminAction::Ban,
                Some(icons::CROSS),
                Tone::Plain,
            ),
            action(
                "Разблокировать",
                AdminAction::Unban,
                Some(icons::LOCK_OPEN),
                Tone::Plain,
            ),
        ],
        vec![action(
            "Поиск пользователя",
            AdminAction::Search,
            Some(icons::INFO),
            Tone::Plain,
        )],
        vec![
            action(
                "Выключить бота",
                AdminAction::Shutdown,
                Some(icons::BOT),
                Tone::Plain,
            ),
            action(
                "Рассылка",
                AdminAction::Broadcast,
                Some(icons::MEGAPHONE),
                Tone::Plain,
            ),
        ],
        back(AdminAction::Back),
    ])
}

pub fn back_to_panel() -> InlineKeyboardMarkup {
    markup([back(AdminAction::Panel)])
}

pub fn ban_terms() -> InlineKeyboardMarkup {
    let terms = BanTerm::CHOICES.into_iter().map(|term| {
        let icon = if term == BanTerm::Forever {
            icons::CROSS
        } else {
            icons::CALENDAR
        };
        vec![action(
            term.label(),
            AdminAction::BanDuration(term),
            Some(icon),
            Tone::Plain,
        )]
    });
    markup(terms.chain([back(AdminAction::Panel)]))
}

pub fn shutdown_cancel() -> InlineKeyboardMarkup {
    markup([vec![action(
        "Отменить",
        AdminAction::ShutdownCancel,
        Some(icons::CROSS),
        Tone::Plain,
    )]])
}

pub fn shutdown_enable() -> InlineKeyboardMarkup {
    markup([vec![action(
        "Включить",
        AdminAction::ShutdownEnable,
        Some(icons::CHECK),
        Tone::Plain,
    )]])
}

fn abort_row() -> Row {
    vec![action(
        "Отмена",
        AdminAction::Panel,
        Some(icons::BACK),
        Tone::Plain,
    )]
}

pub fn broadcast_step() -> InlineKeyboardMarkup {
    markup([abort_row()])
}

pub fn broadcast_media_step() -> InlineKeyboardMarkup {
    markup([
        vec![action(
            "Пропустить",
            AdminAction::BroadcastSkipMedia,
            Some(icons::HIDDEN),
            Tone::Plain,
        )],
        abort_row(),
    ])
}

pub fn broadcast_button_choice() -> InlineKeyboardMarkup {
    markup([
        vec![action(
            "Добавить кнопку",
            AdminAction::BroadcastAddButton,
            Some(icons::ADD_TEXT),
            Tone::Plain,
        )],
        vec![action(
            "Без кнопки",
            AdminAction::BroadcastSkipButton,
            Some(icons::HIDDEN),
            Tone::Plain,
        )],
        abort_row(),
    ])
}

fn style_button(
    label: &str,
    style: BroadcastStyle,
    tone: Tone,
) -> paperplane::types::InlineKeyboardButton {
    action(label, AdminAction::BroadcastStyle(style), None, tone)
}

pub fn broadcast_styles() -> InlineKeyboardMarkup {
    markup([
        vec![
            style_button("Обычная", BroadcastStyle::Plain, Tone::Plain),
            style_button("Синяя", BroadcastStyle::Primary, Tone::Primary),
        ],
        vec![
            style_button("Зелёная", BroadcastStyle::Success, Tone::Success),
            style_button("Красная", BroadcastStyle::Danger, Tone::Danger),
        ],
        abort_row(),
    ])
}

pub fn broadcast_confirm() -> InlineKeyboardMarkup {
    markup([vec![
        action(
            "Отправить",
            AdminAction::BroadcastConfirm,
            Some(icons::SEND),
            Tone::Plain,
        ),
        action(
            "Отмена",
            AdminAction::BroadcastCancel,
            Some(icons::CROSS),
            Tone::Plain,
        ),
    ]])
}
