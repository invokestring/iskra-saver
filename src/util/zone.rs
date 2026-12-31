use std::str::FromStr;
use std::sync::LazyLock;

use chrono::{DateTime, FixedOffset, Local, NaiveDateTime, Utc};
use chrono_tz::{TZ_VARIANTS, Tz};
use regex::Regex;

const FIXED_OFFSET_PREFIX: &str = "offset:";
pub const MAX_OFFSET_MINUTES: i32 = 1_080;
const MOSCOW_UTC_OFFSET_MINUTES: i32 = 180;

const CITY_ALIASES: &[(&str, i32)] = &[
    ("москва", 180),
    ("moscow", 180),
    ("санкт петербург", 180),
    ("санкт-петербург", 180),
    ("питер", 180),
    ("saint petersburg", 180),
    ("st petersburg", 180),
    ("st. petersburg", 180),
    ("калининград", 120),
    ("kaliningrad", 120),
    ("самара", 240),
    ("samara", 240),
    ("екатеринбург", 300),
    ("yekaterinburg", 300),
    ("екб", 300),
    ("омск", 360),
    ("omsk", 360),
    ("новосибирск", 420),
    ("novosibirsk", 420),
    ("томск", 420),
    ("tomsk", 420),
    ("кемерово", 420),
    ("кемеровская область", 420),
    ("красноярск", 420),
    ("krasnoyarsk", 420),
    ("иркутск", 480),
    ("irkutsk", 480),
    ("якутск", 540),
    ("yakutsk", 540),
    ("владивосток", 600),
    ("vladivostok", 600),
    ("хабаровск", 600),
    ("khabarovsk", 600),
    ("магадан", 660),
    ("magadan", 660),
    ("южно сахалинск", 660),
    ("южно-сахалинск", 660),
    ("sakhalin", 660),
    ("камчатка", 720),
    ("petropavlovsk kamchatsky", 720),
    ("петропавловск камчатский", 720),
    ("казань", 180),
    ("kazan", 180),
    ("нижний новгород", 180),
    ("nizhny novgorod", 180),
    ("челябинск", 300),
    ("chelyabinsk", 300),
    ("уфа", 300),
    ("ufa", 300),
    ("пермь", 300),
    ("perm", 300),
    ("краснодар", 180),
    ("krasnodar", 180),
    ("сочи", 180),
    ("sochi", 180),
    ("воронеж", 180),
    ("voronezh", 180),
    ("волгоград", 180),
    ("volgograd", 180),
    ("ростов", 180),
    ("ростов на дону", 180),
    ("rostov", 180),
    ("rostov on don", 180),
    ("тюмень", 300),
    ("tyumen", 300),
    ("сургут", 300),
    ("surgut", 300),
];

const FALLBACK_IANA_OFFSETS: &[(&str, i32)] = &[
    ("Europe/Moscow", 180),
    ("Europe/Kaliningrad", 120),
    ("Europe/Samara", 240),
    ("Asia/Yekaterinburg", 300),
    ("Asia/Omsk", 360),
    ("Asia/Novosibirsk", 420),
    ("Asia/Tomsk", 420),
    ("Asia/Novokuznetsk", 420),
    ("Asia/Krasnoyarsk", 420),
    ("Asia/Irkutsk", 480),
    ("Asia/Yakutsk", 540),
    ("Asia/Vladivostok", 600),
    ("Asia/Magadan", 660),
    ("Asia/Sakhalin", 660),
    ("Asia/Kamchatka", 720),
];

static OFFSET_FROM_MOSCOW: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([+-])[ \t\n\x0b\f\r]*([0-9]{1,2})(?::?([0-9]{2}))?$")
        .expect("valid offset pattern")
});

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zone {
    Fixed(FixedOffset),
    Named(Tz),
    Server,
}

impl Zone {
    pub fn parse(timezone_id: &str) -> Option<Self> {
        if let Some(minutes) = parse_fixed_offset_id(timezone_id) {
            if !(-MAX_OFFSET_MINUTES..=MAX_OFFSET_MINUTES).contains(&minutes) {
                return None;
            }
            return FixedOffset::east_opt(minutes * 60).map(Self::Fixed);
        }
        Tz::from_str(timezone_id).ok().map(Self::Named)
    }

    pub fn local(self, moment: DateTime<Utc>) -> NaiveDateTime {
        match self {
            Self::Fixed(offset) => moment.with_timezone(&offset).naive_local(),
            Self::Named(zone) => moment.with_timezone(&zone).naive_local(),
            Self::Server => moment.with_timezone(&Local).naive_local(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedZone {
    pub timezone_id: String,
    pub display_label: String,
}

pub fn fixed_offset_id(total_minutes: i32) -> String {
    format!("{FIXED_OFFSET_PREFIX}{total_minutes}")
}

fn parse_fixed_offset_id(value: &str) -> Option<i32> {
    value.strip_prefix(FIXED_OFFSET_PREFIX)?.parse().ok()
}

fn normalize_zone_text(value: &str) -> String {
    let replaced = value.trim().replace('_', " ").replace('/', " / ");
    replaced
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .replace('ё', "е")
}

fn offset_label(prefix: &str, total_minutes: i32) -> String {
    let sign = if total_minutes >= 0 { '+' } else { '-' };
    let (hours, minutes) = (total_minutes.abs() / 60, total_minutes.abs() % 60);
    if minutes == 0 {
        format!("{prefix}{sign}{hours}")
    } else {
        format!("{prefix}{sign}{hours}:{minutes:02}")
    }
}

fn last_raw_segment(zone_name: &str) -> &str {
    zone_name.rsplit('/').next().unwrap_or(zone_name)
}

fn last_segment(zone_name: &str) -> String {
    last_raw_segment(zone_name).replace('_', " ")
}

fn resolve_offset_from_moscow(value: &str) -> Option<ResolvedZone> {
    let captures = OFFSET_FROM_MOSCOW.captures(value)?;
    let hours: i32 = captures[2].parse().ok()?;
    let minutes: i32 = captures
        .get(3)
        .map_or(Some(0), |found| found.as_str().parse().ok())?;
    if hours > 23 || minutes > 59 {
        return None;
    }
    let magnitude = hours * 60 + minutes;
    let delta = if &captures[1] == "-" {
        -magnitude
    } else {
        magnitude
    };
    let total = MOSCOW_UTC_OFFSET_MINUTES + delta;
    (total.abs() <= MAX_OFFSET_MINUTES).then(|| ResolvedZone {
        timezone_id: fixed_offset_id(total),
        display_label: offset_label("МСК", delta),
    })
}

fn zone_names() -> impl Iterator<Item = &'static str> {
    TZ_VARIANTS.iter().map(|zone| zone.name())
}

fn lookup(table: &[(&str, i32)], key: &str) -> Option<i32> {
    table
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, minutes)| *minutes)
}

fn resolve_by_name(value: &str) -> Option<ResolvedZone> {
    let trimmed = value.trim();
    if zone_names().any(|zone| zone == trimmed) {
        return Some(ResolvedZone {
            timezone_id: trimmed.to_owned(),
            display_label: last_segment(trimmed),
        });
    }
    if let Some(minutes) = lookup(FALLBACK_IANA_OFFSETS, trimmed) {
        return Some(ResolvedZone {
            timezone_id: fixed_offset_id(minutes),
            display_label: last_segment(trimmed),
        });
    }
    let normalized = normalize_zone_text(trimmed);
    if let Some(minutes) = lookup(CITY_ALIASES, &normalized) {
        return Some(ResolvedZone {
            timezone_id: fixed_offset_id(minutes),
            display_label: trimmed.to_owned(),
        });
    }
    if let Some(zone) = zone_names().find(|zone| normalize_zone_text(zone) == normalized) {
        return Some(ResolvedZone {
            timezone_id: zone.to_owned(),
            display_label: last_segment(zone),
        });
    }
    zone_names()
        .find(|zone| normalize_zone_text(last_raw_segment(zone)) == normalized)
        .map(|zone| ResolvedZone {
            timezone_id: zone.to_owned(),
            display_label: trimmed.to_owned(),
        })
}

pub fn resolve(raw_value: &str) -> Option<ResolvedZone> {
    let value = raw_value.trim();
    if value.is_empty() {
        return None;
    }
    if OFFSET_FROM_MOSCOW.is_match(value) {
        return resolve_offset_from_moscow(value);
    }
    resolve_by_name(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_cities_offsets_and_iana_names() {
        assert_eq!(
            resolve("Москва").map(|zone| zone.timezone_id),
            Some("offset:180".to_owned())
        );
        let plus_nine = resolve("+9").expect("offset");
        assert_eq!(plus_nine.timezone_id, "offset:720");
        assert_eq!(plus_nine.display_label, "МСК+9");
        assert_eq!(
            resolve("Europe/Berlin").map(|zone| zone.timezone_id),
            Some("Europe/Berlin".to_owned())
        );
        assert_eq!(
            resolve("berlin").map(|zone| zone.timezone_id),
            Some("Europe/Berlin".to_owned())
        );
        assert_eq!(resolve("Atlantis"), None);
    }

    #[test]
    fn parses_stored_zone_ids() {
        assert!(matches!(Zone::parse("offset:180"), Some(Zone::Fixed(_))));
        assert!(matches!(Zone::parse("Europe/Berlin"), Some(Zone::Named(_))));
        assert_eq!(Zone::parse("offset:5000"), None);
        assert_eq!(Zone::parse("offset:-2147483648"), None);
    }
}
