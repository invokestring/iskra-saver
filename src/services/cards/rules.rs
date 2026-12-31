use std::time::Duration;

use crate::util::{card_cooldown, text};

pub const MIN_INTERVAL: Duration = Duration::from_secs(60);
pub const MAX_INTERVAL: Duration = Duration::from_secs(7 * 24 * 3_600);
const MAX_COMMAND_CHARS: usize = 64;
const RESULT_LIMIT: usize = 180;
const BLOCKED_USERNAMES: [&str; 1] = ["kotokrollcardsbot"];
const LINK_PREFIXES: [&str; 3] = ["https://t.me/", "http://t.me/", "t.me/"];
pub const KNOWN_COMMANDS: [&str; 5] = ["/card", "доду", "куки", "/getcard", "комару"];

pub fn clamp_interval(interval: Duration) -> Duration {
    interval.clamp(MIN_INTERVAL, MAX_INTERVAL)
}

pub fn normalize_command(raw_value: &str) -> Option<String> {
    let command = raw_value.trim();
    (!command.is_empty() && command.chars().count() <= MAX_COMMAND_CHARS)
        .then(|| command.to_owned())
}

pub fn parse_interval(raw_value: &str) -> Option<Duration> {
    card_cooldown::parse_interval(raw_value).map(clamp_interval)
}

pub fn is_card_bot_reply(reply: &str) -> bool {
    let result = card_cooldown::parse(reply);
    result.claimed || result.wait.is_some()
}

pub fn is_blocked_target(chat_ref: &str) -> bool {
    let value = chat_ref.trim();
    let lowered = value.to_lowercase();
    let stripped = LINK_PREFIXES
        .iter()
        .find_map(|prefix| lowered.strip_prefix(prefix))
        .unwrap_or(&lowered);
    let username = stripped
        .trim_start_matches('@')
        .split('/')
        .next()
        .unwrap_or_default();
    BLOCKED_USERNAMES.contains(&username)
}

pub fn truncate_result(value: &str) -> String {
    text::truncate_plain(&value.replace('\n', " "), RESULT_LIMIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_known_card_bots_in_any_reference_form() {
        assert!(is_blocked_target("@KotoKrollCardsBot"));
        assert!(is_blocked_target("https://t.me/kotokrollcardsbot/start"));
        assert!(!is_blocked_target("@othercardsbot"));
    }

    #[test]
    fn clamps_intervals_and_commands() {
        assert_eq!(clamp_interval(Duration::from_secs(5)), MIN_INTERVAL);
        assert_eq!(normalize_command("  /card "), Some("/card".to_owned()));
        assert_eq!(normalize_command("   "), None);
    }
}
