pub mod admin;
pub mod auto_responder;
pub mod cards;
pub mod onliner;
pub mod privacy;
pub mod start;
pub mod stickers;
pub mod timer;

use paperplane::types::{
    DisabledButton, InlineKeyboardButton, InlineKeyboardButtonStyle, InlineKeyboardMarkup,
};

use super::actions::{Action, OnlinerAction};
use super::icons;

pub type Row = Vec<InlineKeyboardButton>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Primary,
    Success,
    Danger,
}

impl Tone {
    fn style(self) -> Option<InlineKeyboardButtonStyle> {
        match self {
            Self::Plain => None,
            Self::Primary => Some(InlineKeyboardButtonStyle::Primary),
            Self::Success => Some(InlineKeyboardButtonStyle::Success),
            Self::Danger => Some(InlineKeyboardButtonStyle::Danger),
        }
    }
}

fn button(
    text: &str,
    icon: Option<&str>,
    style: Option<InlineKeyboardButtonStyle>,
) -> InlineKeyboardButton {
    let mut button = InlineKeyboardButton::new(text);
    button.icon_custom_emoji_id = icon.map(str::to_owned);
    button.style = style;
    button
}

pub fn action(
    text: &str,
    action: impl Action,
    icon: Option<&str>,
    tone: Tone,
) -> InlineKeyboardButton {
    let mut button = button(text, icon, tone.style());
    button.callback_data = Some(action.encode());
    button
}

pub fn inactive(text: &str, icon: &str) -> InlineKeyboardButton {
    let mut button = button(text, Some(icon), None);
    button.disabled = Some(DisabledButton::new());
    button
}

pub fn link(
    text: &str,
    url: &str,
    icon: Option<&str>,
    style: Option<InlineKeyboardButtonStyle>,
) -> InlineKeyboardButton {
    let mut button = button(text, icon, style);
    button.url = Some(url.to_owned());
    button
}

pub fn markup(rows: impl IntoIterator<Item = Row>) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(rows.into_iter().collect::<Vec<_>>())
}

pub fn message_author(user_id: i64, username: Option<&str>) -> InlineKeyboardMarkup {
    let url = match username.filter(|name| {
        !name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    }) {
        Some(name) => format!("https://t.me/{name}?profile"),
        None => format!("tg://user?id={user_id}"),
    };
    markup([vec![link("Кто писал?", &url, Some(icons::AUTHOR), None)]])
}

pub fn back(target: impl Action) -> Row {
    vec![action("Назад", target, Some(icons::BACK), Tone::Plain)]
}

pub fn cancel(target: impl Action) -> Row {
    vec![action("Отмена", target, Some(icons::CROSS), Tone::Danger)]
}

pub struct ToggleIcons {
    pub on: &'static str,
    pub off: &'static str,
}

pub const LOCK_ICONS: ToggleIcons = ToggleIcons {
    on: icons::LOCK_OPEN,
    off: icons::LOCK_CLOSED,
};

pub fn toggle<A: Action>(enabled: bool, enable: A, disable: A, icons: &ToggleIcons) -> Row {
    if enabled {
        vec![action("Выключить", disable, Some(icons.off), Tone::Danger)]
    } else {
        vec![action("Включить", enable, Some(icons.on), Tone::Success)]
    }
}

pub fn authorize_for_cards() -> Row {
    vec![action(
        "Авторизовать аккаунт",
        OnlinerAction::AuthorizeForCards,
        Some(icons::SETTINGS),
        Tone::Primary,
    )]
}

pub const fn status_icon(enabled: bool) -> &'static str {
    if enabled { icons::CHECK } else { icons::CROSS }
}

pub fn switch_label<'a>(enabled: bool, on: &'a str, off: &'a str) -> (&'a str, &'static str) {
    (if enabled { on } else { off }, status_icon(enabled))
}
