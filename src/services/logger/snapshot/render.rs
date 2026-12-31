use super::content::STICKER_ICON;
use crate::state::snapshot::{ContentKind, MessageSnapshot};
use crate::ui::format;
use crate::util::html;

pub const QUOTE_LIMIT: usize = 1500;
const MISSING_DESCRIPTION: &str = "неизвестно";
const MISSING_QUOTE: &str = "Предыдущей версии нет в кеше";
const NO_CAPTION: &str = "Без подписи";
const STICKER_LABEL: &str = "Стикер";

pub fn first_name_link(snapshot: &MessageSnapshot) -> String {
    format::entity_link(
        Some(&format::first_name_of(Some(&snapshot.sender_name))),
        snapshot.sender_username.as_deref(),
        snapshot.sender_user_id,
        false,
    )
}

pub fn description(snapshot: Option<&MessageSnapshot>) -> String {
    let Some(snapshot) = snapshot else {
        return MISSING_DESCRIPTION.to_owned();
    };
    match snapshot
        .sticker_set_name
        .as_deref()
        .filter(|_| snapshot.content == ContentKind::Sticker)
    {
        Some(set_name) => format!(
            "{}\n{STICKER_ICON} Набор: <a href=\"https://t.me/addstickers/{}\">{}</a>",
            snapshot.description,
            html::url_quote(set_name),
            html::quote(set_name)
        ),
        None => snapshot.description.clone(),
    }
}

pub fn quote_text(snapshot: Option<&MessageSnapshot>, limit: usize) -> String {
    let Some(snapshot) = snapshot else {
        return MISSING_QUOTE.to_owned();
    };
    if let Some(text) = snapshot.text.as_deref().filter(|text| !text.is_empty()) {
        return html::render_entities_clipped(text, &snapshot.text_entities, limit);
    }
    if let Some(caption) = snapshot
        .caption
        .as_deref()
        .filter(|caption| !caption.is_empty())
    {
        return format!(
            "Подпись: {}",
            html::render_entities_clipped(caption, &snapshot.caption_entities, limit)
        );
    }
    if snapshot.content.is_captioned() {
        return NO_CAPTION.to_owned();
    }
    if snapshot.content == ContentKind::Sticker {
        return match snapshot.sticker_emoji.as_deref() {
            Some(emoji) => format!("{STICKER_LABEL}: {}", html::quote(emoji)),
            None => STICKER_LABEL.to_owned(),
        };
    }
    description(Some(snapshot))
}
