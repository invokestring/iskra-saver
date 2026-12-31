use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;

use crate::util::text::normalize_folded;

const WAIT_MARKERS: &[&str] = &[
    "через",
    "подожд",
    "кулдаун",
    "кд ",
    "cooldown",
    "попробуй",
    "осталось",
    "еще",
    "wait",
    "next",
    "доступна",
    "недоступ",
];
const SUCCESS_MARKERS: &[&str] = &[
    "поймана карточка",
    "поймал",
    "вы нашли",
    "коллекция пополнилась",
    "ваша!",
    "выпала",
    "карточка +",
    "карточка получена",
    "получена карточка",
    "добавлена в коллекцию",
    "you got",
    "you found",
];
const ABSOLUTE_TIME_WORDS: &[&str] = &["в", "до", "at", "until"];
const MINUTES_PER_HOUR: u64 = 60;
const MAX_INTERVAL_DIGITS: usize = 9;
const MAX_PARSED_SECONDS: u64 = 3_650 * 86_400;

static CLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([0-9]{1,9}):([0-9]{2})(?::([0-9]{2}))?").expect("valid clock pattern")
});
static DURATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([0-9]{1,9}(?:[.,][0-9]{1,3})?)[ \t\n\x0b\f\r]*([а-яa-z]+)")
        .expect("valid duration pattern")
});
static PRECEDING_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([а-яa-z]+)[^а-яa-z0-9]*$").expect("valid preceding word pattern")
});

fn unit_seconds(unit: &str) -> Option<u64> {
    let seconds = match unit {
        "дней" | "дня" | "день" | "дн" | "д" | "days" | "day" | "d" => 86_400,
        "часов" | "часа" | "час" | "ч" | "hours" | "hour" | "hrs" | "hr" | "h" => {
            3_600
        }
        "минут" | "минуты" | "минуту" | "минута" | "мин" | "м" | "minutes" | "minute" | "mins"
        | "min" | "m" => 60,
        "секунд" | "секунды" | "секунду" | "секунда" | "сек" | "с" | "seconds" | "second"
        | "secs" | "sec" | "s" => 1,
        _ => return None,
    };
    Some(seconds)
}

#[derive(Default)]
pub struct CardReply {
    pub claimed: bool,
    pub wait: Option<Duration>,
}

fn has_wait_marker(text: &str) -> bool {
    WAIT_MARKERS.iter().any(|marker| text.contains(marker))
}

fn is_award(line: &str, waiting: bool) -> bool {
    if [
        "не поймал",
        "не выпала",
        "не получена",
        "уже получена",
        "уже поймал",
    ]
    .iter()
    .any(|marker| line.contains(marker))
    {
        return false;
    }
    SUCCESS_MARKERS.iter().any(|marker| line.contains(marker))
        || (!waiting && (line.contains("новая карточка") || line.contains("ваша карточка")))
}

fn sum_units(normalized: &str) -> u64 {
    let total: f64 = DURATION
        .captures_iter(normalized)
        .filter_map(|captures| {
            let multiplier = unit_seconds(&captures[2])?;
            let amount: f64 = captures[1].replace(',', ".").parse().ok()?;
            Some(amount * multiplier as f64)
        })
        .sum();
    (total.max(0.0) as u64).min(MAX_PARSED_SECONDS)
}

fn is_absolute_time(preceding: &str) -> bool {
    PRECEDING_WORD
        .captures(preceding)
        .is_some_and(|captures| ABSOLUTE_TIME_WORDS.contains(&&captures[1]))
}

fn clock_seconds(normalized: &str) -> u64 {
    CLOCK
        .captures_iter(normalized)
        .find_map(|captures| {
            let whole = captures.get(0)?;
            let preceding = &normalized[..whole.start()];
            if !has_wait_marker(preceding) || is_absolute_time(preceding) {
                return None;
            }
            let hours: u64 = captures[1].parse().ok()?;
            let minutes: u64 = captures[2].parse().ok()?;
            let seconds: u64 = captures
                .get(3)
                .map_or(Some(0), |value| value.as_str().parse().ok())?;
            if minutes >= MINUTES_PER_HOUR || seconds >= MINUTES_PER_HOUR {
                return None;
            }
            Some((hours * 3_600 + minutes * 60 + seconds).min(MAX_PARSED_SECONDS))
        })
        .unwrap_or(0)
}

pub fn parse(text: &str) -> CardReply {
    let normalized = normalize_folded(text);
    let waiting = has_wait_marker(&normalized);
    let claimed = normalized.lines().any(|line| is_award(line, waiting));
    let wait = if waiting {
        let total = match sum_units(&normalized) {
            0 => clock_seconds(&normalized),
            units => units,
        };
        (total > 0).then(|| Duration::from_secs(total))
    } else {
        None
    };
    CardReply { claimed, wait }
}

pub fn describe(duration: Duration) -> String {
    let seconds = duration.as_secs();
    let (hours, remainder) = (seconds / 3_600, seconds % 3_600);
    let (minutes, rest) = (remainder / 60, remainder % 60);
    let mut parts = Vec::with_capacity(3);
    if hours > 0 {
        parts.push(format!("{hours}ч"));
    }
    if minutes > 0 || hours > 0 {
        parts.push(format!("{minutes}м"));
    }
    parts.push(format!("{rest}с"));
    parts.join(" ")
}

pub fn parse_interval(raw_value: &str) -> Option<Duration> {
    let value = raw_value.trim();
    if value.is_empty() {
        return None;
    }
    if value.len() <= MAX_INTERVAL_DIGITS && value.bytes().all(|byte| byte.is_ascii_digit()) {
        let minutes: u64 = value.parse().ok()?;
        return (minutes > 0).then(|| Duration::from_secs((minutes * 60).min(MAX_PARSED_SECONDS)));
    }
    let total = sum_units(&normalize_folded(value));
    (total > 0).then(|| Duration::from_secs(total))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(text: &str) -> Option<u64> {
        parse(text).wait.map(|duration| duration.as_secs())
    }

    #[test]
    fn countdown_is_not_an_award() {
        let reply = parse("⏰ Новая карточка будет доступна через 22с");
        assert!(!reply.claimed);
        assert_eq!(reply.wait, Some(Duration::from_secs(22)));
        assert!(!parse("Ваша карточка ещё недоступна").claimed);
        assert!(!parse("Новая карточка\nбудет доступна через 22с").claimed);
        assert!(!parse("Вы не поймали карточку. Попробуйте через 1 мин.").claimed);
        assert!(!parse("Новая карточка не выпала").claimed);
    }

    #[test]
    fn award_can_include_the_next_countdown() {
        assert!(parse("Новая карточка: Дракон").claimed);
        let reply = parse("Вы нашли редкую карточку!\n⏰ Новая карточка будет доступна через 22с");
        assert!(reply.claimed);
        assert_eq!(reply.wait, Some(Duration::from_secs(22)));
        assert!(parse("Карточка получена! Следующая через 2ч").claimed);
    }

    #[test]
    fn explicit_units_win_over_clock() {
        assert_eq!(
            seconds("Следующая карточка через 2 ч. (в 18:45)"),
            Some(7_200)
        );
        assert_eq!(seconds("Подождите 2ч 59м"), Some(10_740));
        assert_eq!(seconds("осталось 179 мин."), Some(10_740));
        assert_eq!(seconds("через 1.5ч"), Some(5_400));
    }

    #[test]
    fn absolute_time_is_not_a_duration() {
        assert_eq!(seconds("Карточка доступна в 14:30"), None);
        assert_eq!(seconds("Подожди 01:02:03"), Some(3_723));
    }

    #[test]
    fn units_match_whole_words() {
        assert_eq!(seconds("ещё 150 монет"), None);
    }

    #[test]
    fn interval_accepts_plain_minutes_and_units() {
        assert_eq!(
            parse_interval("180").map(|value| value.as_secs()),
            Some(10_800)
        );
        assert_eq!(
            parse_interval("1ч 30м").map(|value| value.as_secs()),
            Some(5_400)
        );
        assert_eq!(parse_interval("abc"), None);
    }

    #[test]
    fn describe_formats_hours_minutes_seconds() {
        assert_eq!(describe(Duration::from_secs(3_723)), "1ч 2м 3с");
        assert_eq!(describe(Duration::from_secs(5)), "5с");
    }
}
