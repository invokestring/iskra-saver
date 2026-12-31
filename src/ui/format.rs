use chrono::Datelike;
use paperplane::types::{Chat, User};

use crate::util::html;
use crate::util::time::Timestamp;
use crate::util::zone::Zone;

pub const DEFAULT_PERSON: &str = "Пользователь";
pub const UNKNOWN: &str = "неизвестно";
const SHORT_DATE_FORMAT: &str = "%d.%m.%Y %H:%M";
const SIZE_UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
const MONTHS_RU: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeStyle {
    DateTime,
    Relative,
}

impl TimeStyle {
    fn code(self) -> &'static str {
        match self {
            Self::DateTime => "dt",
            Self::Relative => "r",
        }
    }
}

pub fn joined_name(first: &str, last: Option<&str>) -> String {
    match last.filter(|value| !value.is_empty()) {
        Some(last) => format!("{first} {last}"),
        None => first.to_owned(),
    }
}

pub fn user_full_name(user: &User) -> String {
    joined_name(&user.first_name, user.last_name.as_deref())
}

pub fn chat_title(chat: &Chat) -> Option<String> {
    if let Some(title) = chat.title.as_deref().filter(|title| !title.is_empty()) {
        return Some(title.to_owned());
    }
    let first = chat.first_name.as_deref().filter(|name| !name.is_empty())?;
    Some(joined_name(first, chat.last_name.as_deref()))
}

pub fn first_name_of(name: Option<&str>) -> String {
    let normalized = name.unwrap_or_default().trim();
    normalized
        .split([' ', '\t', '\n'])
        .next()
        .filter(|first| !first.is_empty())
        .unwrap_or(DEFAULT_PERSON)
        .to_owned()
}

fn display_name(name: Option<&str>) -> &str {
    name.map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(DEFAULT_PERSON)
}

fn profile_href(username: Option<&str>, entity_id: Option<i64>) -> Option<String> {
    if let Some(username) = username.filter(|value| !value.is_empty()) {
        return Some(format!("https://t.me/{}", html::url_quote(username)));
    }
    entity_id
        .filter(|id| *id > 0)
        .map(|id| format!("tg://user?id={id}"))
}

fn linked(label: String, username: Option<&str>, entity_id: Option<i64>) -> String {
    match profile_href(username, entity_id) {
        Some(href) => format!("<a href=\"{href}\">{label}</a>"),
        None => label,
    }
}

pub fn entity_link(
    name: Option<&str>,
    username: Option<&str>,
    entity_id: Option<i64>,
    prefer_username: bool,
) -> String {
    let label = match username.filter(|value| prefer_username && !value.is_empty()) {
        Some(username) => format!("@{username}"),
        None => display_name(name).to_owned(),
    };
    linked(html::quote(&label), username, entity_id)
}

pub fn size(bytes: Option<u64>) -> String {
    let Some(bytes) = bytes.filter(|bytes| *bytes > 0) else {
        return String::new();
    };
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < SIZE_UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", SIZE_UNITS[unit])
}

pub fn duration(seconds: Option<u64>) -> String {
    let Some(seconds) = seconds else {
        return String::new();
    };
    let (hours, minutes, rest) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{rest:02}")
    } else {
        format!("{minutes}:{rest:02}")
    }
}

pub fn join_non_empty<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" | ")
}

pub fn long_date(value: Option<Timestamp>) -> String {
    let Some(value) = value else {
        return UNKNOWN.to_owned();
    };
    let moment = value.to_utc();
    format!(
        "{} {} {} года",
        moment.day(),
        MONTHS_RU[moment.month0() as usize],
        moment.year()
    )
}

pub fn short_date(value: Option<Timestamp>, zone: Zone) -> String {
    match value {
        Some(value) => zone
            .local(value.to_utc())
            .format(SHORT_DATE_FORMAT)
            .to_string(),
        None => UNKNOWN.to_owned(),
    }
}

pub fn time_html(value: Option<Timestamp>, zone: Zone, style: TimeStyle) -> String {
    let Some(moment) = value else {
        return UNKNOWN.to_owned();
    };
    let fallback = html::quote(&short_date(value, zone));
    format!(
        "<tg-time unix=\"{}\" format=\"{}\">{fallback}</tg-time>",
        moment.unix(),
        style.code()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_sizes_and_durations() {
        assert_eq!(size(Some(1536)), "1.5 KB");
        assert_eq!(size(None), "");
        assert_eq!(duration(Some(3725)), "1:02:05");
        assert_eq!(duration(Some(65)), "1:05");
    }

    #[test]
    fn links_prefer_username_when_asked() {
        assert_eq!(
            entity_link(Some("Lumi"), Some("iskra_demo_lumi"), Some(5), true),
            "<a href=\"https://t.me/iskra_demo_lumi\">@iskra_demo_lumi</a>"
        );
        assert_eq!(
            entity_link(None, None, Some(7), false),
            "<a href=\"tg://user?id=7\">Пользователь</a>"
        );
        assert_eq!(entity_link(Some("A<b"), None, None, false), "A&lt;b");
    }

    #[test]
    fn first_name_takes_first_word() {
        assert_eq!(first_name_of(Some("  Lumi Starbyte ")), "Lumi");
        assert_eq!(first_name_of(None), DEFAULT_PERSON);
    }

    #[test]
    fn long_date_uses_genitive_month() {
        assert_eq!(
            long_date(Some(Timestamp::from_unix(0))),
            "1 января 1970 года"
        );
    }
}
