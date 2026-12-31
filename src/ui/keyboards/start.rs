use paperplane::types::{InlineKeyboardMarkup, WebAppInfo};

use super::{Row, Tone, action, back, link, markup};
use crate::config;
use crate::ui::actions::{
    CardsAction, OnlinerAction, PrivacyAction, ResponderAction, StartAction, StickerAction,
    TimerAction,
};
use crate::ui::icons;

fn modules_and_support() -> Row {
    vec![
        action(
            "Модули",
            StartAction::Features,
            Some(icons::FEATURES),
            Tone::Plain,
        ),
        link(
            "Поддержка",
            &config::get().support_url,
            Some(icons::PROFILE),
            None,
        ),
    ]
}

pub fn home(url: Option<&str>) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    if let Some(url) = url {
        let mut open = super::button("Открыть мини-приложение", None, Tone::Primary.style());
        open.web_app = Some(WebAppInfo::new(url));
        rows.push(vec![open]);
    }
    rows.extend([
        vec![action(
            "Инструкция",
            StartAction::Instruction,
            Some(icons::INFO),
            Tone::Plain,
        )],
        modules_and_support(),
        vec![action(
            "Конфиденциальность",
            PrivacyAction::Menu,
            Some(icons::LOCK_CLOSED),
            Tone::Plain,
        )],
    ]);
    markup(rows)
}

pub fn instruction() -> InlineKeyboardMarkup {
    markup([modules_and_support(), back(StartAction::Home)])
}

pub fn features() -> InlineKeyboardMarkup {
    markup([
        vec![
            action(
                "Автоответчик",
                ResponderAction::Menu,
                Some(icons::AUTO_RESPONDER),
                Tone::Plain,
            ),
            action(
                "Тайм-статус",
                TimerAction::Menu,
                Some(icons::TIMER),
                Tone::Plain,
            ),
        ],
        vec![action(
            "Онлайнер",
            OnlinerAction::Menu,
            Some(icons::ONLINER),
            Tone::Plain,
        )],
        vec![action(
            "Карточки",
            CardsAction::Menu,
            Some(icons::CARDS),
            Tone::Plain,
        )],
        vec![action(
            "Чистка стикеров",
            StickerAction::Menu,
            Some(icons::STICKER),
            Tone::Plain,
        )],
        back(StartAction::Home),
    ])
}

pub fn required_subscription() -> InlineKeyboardMarkup {
    markup([vec![link(
        "Подписаться",
        &config::get().channel_url,
        Some(icons::SEND),
        None,
    )]])
}
