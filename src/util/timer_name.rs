use std::sync::LazyLock;

use chrono::NaiveDateTime;
use regex::Regex;

pub const FORMAT_KEYS: [[TimerFormat; 2]; 3] = [
    [TimerFormat::Square, TimerFormat::Square12],
    [TimerFormat::Round, TimerFormat::Round12],
    [TimerFormat::Plain, TimerFormat::Plain12],
];
pub const POSITION_KEYS: [TimerPosition; 3] = [
    TimerPosition::Start,
    TimerPosition::Middle,
    TimerPosition::End,
];
const MAX_NAME_LENGTH: usize = 64;
const TIMER_MARKER: &str = r"(?:\[[0-9]{2}:[0-9]{2}(?: [AP]M)?\]|\([0-9]{2}:[0-9]{2}(?: [AP]M)?\)|[0-9]{2}:[0-9]{2}(?: [AP]M\b)?)";
const SPACES: &str = r"[ \t\n\x0b\f\r]*";

static TIMER_SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!("(?:{SPACES}{TIMER_MARKER})+{SPACES}$"))
        .expect("valid timer suffix pattern")
});
static TIMER_PREFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!("^(?:{TIMER_MARKER}{SPACES})+")).expect("valid timer prefix pattern")
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerFormat {
    Square,
    Round,
    Plain,
    Square12,
    Round12,
    Plain12,
}

impl TimerFormat {
    pub fn parse(key: &str) -> Option<Self> {
        FORMAT_KEYS
            .into_iter()
            .flatten()
            .find(|format| format.key() == key)
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Square => "square",
            Self::Round => "round",
            Self::Plain => "plain",
            Self::Square12 => "square12",
            Self::Round12 => "round12",
            Self::Plain12 => "plain12",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Square => "[17:30]",
            Self::Round => "(17:30)",
            Self::Plain => "17:30",
            Self::Square12 => "[05:30 PM]",
            Self::Round12 => "(05:30 PM)",
            Self::Plain12 => "05:30 PM",
        }
    }

    pub fn render(self, local_time: NaiveDateTime) -> String {
        let pattern = match self {
            Self::Square => "[%H:%M]",
            Self::Round => "(%H:%M)",
            Self::Plain => "%H:%M",
            Self::Square12 => "[%I:%M %p]",
            Self::Round12 => "(%I:%M %p)",
            Self::Plain12 => "%I:%M %p",
        };
        local_time.format(pattern).to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerPosition {
    Start,
    Middle,
    End,
}

impl TimerPosition {
    pub fn parse(key: &str) -> Option<Self> {
        POSITION_KEYS
            .into_iter()
            .find(|position| position.key() == key)
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Middle => "middle",
            Self::End => "end",
        }
    }

    pub fn label(self, format: TimerFormat) -> String {
        let clock = format.label();
        match self {
            Self::Start => format!("{clock} Имя"),
            Self::Middle => format!("Имя {clock} Фамилия"),
            Self::End => format!("Имя {clock}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameParts {
    pub first_name: String,
    pub last_name: Option<String>,
}

pub fn strip_timer_marks(value: &str) -> String {
    let without_suffix = TIMER_SUFFIX.replace(value.trim(), "");
    TIMER_PREFIX
        .replace(without_suffix.trim(), "")
        .trim()
        .to_owned()
}

pub fn sanitize_base_name(first_name: &str, last_name: Option<&str>) -> NameParts {
    let last = last_name
        .map(strip_timer_marks)
        .filter(|name| !name.is_empty());
    NameParts {
        first_name: strip_timer_marks(first_name),
        last_name: last,
    }
}

fn attach_timer(name: &str, timer: &str, at_start: bool) -> String {
    if name.is_empty() {
        return timer.to_owned();
    }
    let available = MAX_NAME_LENGTH.saturating_sub(timer.chars().count() + 1);
    let name = name
        .char_indices()
        .nth(available)
        .map_or(name, |(cut, _)| name[..cut].trim_end());
    if at_start {
        format!("{timer} {name}")
    } else {
        format!("{name} {timer}")
    }
}

pub fn build_name(base: &NameParts, timer: &str, position: TimerPosition) -> NameParts {
    let first = &base.first_name;
    let fits_first = first.chars().count() + timer.chars().count() < MAX_NAME_LENGTH;
    let Some(last) = base.last_name.as_deref() else {
        if fits_first {
            return NameParts {
                first_name: attach_timer(first, timer, position == TimerPosition::Start),
                last_name: None,
            };
        }
        let (first, last) = if position == TimerPosition::Start {
            (timer, first.as_str())
        } else {
            (first.as_str(), timer)
        };
        return NameParts {
            first_name: first.chars().take(MAX_NAME_LENGTH).collect(),
            last_name: Some(last.chars().take(MAX_NAME_LENGTH).collect()),
        };
    };
    if position == TimerPosition::End || (position == TimerPosition::Middle && !fits_first) {
        NameParts {
            first_name: first.chars().take(MAX_NAME_LENGTH).collect(),
            last_name: Some(attach_timer(last, timer, position == TimerPosition::Middle)),
        }
    } else {
        NameParts {
            first_name: attach_timer(first, timer, position == TimerPosition::Start),
            last_name: Some(last.chars().take(MAX_NAME_LENGTH).collect()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twelve_hour_clock_handles_midnight_noon_and_evening() {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 12, 16).unwrap();
        for (hour, display) in [(0, "12:05 AM"), (12, "12:05 PM"), (19, "07:05 PM")] {
            let time = day.and_hms_opt(hour, 5, 0).unwrap();
            assert_eq!(TimerFormat::Plain12.render(time), display);
            assert_eq!(TimerFormat::Square12.render(time), format!("[{display}]"));
            assert_eq!(TimerFormat::Round12.render(time), format!("({display})"));
        }
        let time = day.and_hms_opt(19, 5, 0).unwrap();
        assert_eq!(
            TimerFormat::parse("square").unwrap().render(time),
            "[19:05]"
        );
    }

    #[test]
    fn switching_formats_strips_the_entire_previous_marker() {
        assert_eq!(strip_timer_marks("[11:59 PM] Имя 12:00 AM"), "Имя");
        assert_eq!(strip_timer_marks("(08:41 AM) Фамилия [20:32]"), "Фамилия");
        assert_eq!(strip_timer_marks("AM PM"), "AM PM");
        assert_eq!(strip_timer_marks("17:30 Amber"), "Amber");
    }

    #[test]
    fn strips_marks_from_both_ends() {
        assert_eq!(strip_timer_marks("[12:00] Нова (13:45) 14:00"), "Нова");
        assert_eq!(strip_timer_marks("plain"), "plain");
    }

    #[test]
    fn keeps_the_whole_clock_when_names_reach_telegram_limits() {
        let first = "Я".repeat(MAX_NAME_LENGTH);
        let last = "Ф".repeat(MAX_NAME_LENGTH);
        let clock = "[05:30 PM]";
        for last in [None, Some(last.as_str())] {
            let base = sanitize_base_name(&first, last);
            for position in POSITION_KEYS {
                let parts = build_name(&base, clock, position);
                let surname = parts.last_name.unwrap_or_default();
                assert!(parts.first_name.chars().count() <= MAX_NAME_LENGTH);
                assert!(surname.chars().count() <= MAX_NAME_LENGTH);
                assert!(parts.first_name.contains(clock) || surname.contains(clock));
            }
        }
    }

    #[test]
    fn keeps_last_name_separate() {
        let parts = build_name(
            &sanitize_base_name("Lumi", Some("Starbyte [11:11]")),
            "[12:00]",
            TimerPosition::End,
        );
        assert_eq!(
            parts,
            NameParts {
                first_name: "Lumi".into(),
                last_name: Some("Starbyte [12:00]".into())
            }
        );
        let parts = build_name(
            &sanitize_base_name("Lumi", Some("Starbyte")),
            "[12:00]",
            TimerPosition::Middle,
        );
        assert_eq!(
            parts,
            NameParts {
                first_name: "Lumi [12:00]".into(),
                last_name: Some("Starbyte".into())
            }
        );
    }

    #[test]
    fn places_timer_in_single_name() {
        let parts = build_name(
            &sanitize_base_name("Lumi", None),
            "(12:00)",
            TimerPosition::Start,
        );
        assert_eq!(
            parts,
            NameParts {
                first_name: "(12:00) Lumi".into(),
                last_name: None
            }
        );
    }
}
