use std::sync::LazyLock;

use regex::Regex;

const RESERVED_LINK_SEGMENTS: &[&str] =
    &["joinchat", "addlist", "c", "s", "share", "boost", "proxy"];
const LINK_PREFIXES: &[&str] = &["https://t.me/", "t.me/"];

static NUMERIC_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^-?[0-9]{5,18}$").expect("valid id pattern"));
static PUBLIC_USERNAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z][A-Za-z0-9_]{3,31}$").expect("valid username pattern"));

fn without_link_prefix(value: &str) -> String {
    LINK_PREFIXES
        .iter()
        .find_map(|prefix| value.strip_prefix(prefix))
        .map_or_else(|| value.to_owned(), |rest| format!("@{rest}"))
}

fn first_path_segment(value: &str) -> &str {
    match value.find('/') {
        Some(slash) if slash > 0 => &value[..slash],
        _ => value,
    }
}

pub fn is_public_username(username: &str) -> bool {
    PUBLIC_USERNAME.is_match(username)
        && !RESERVED_LINK_SEGMENTS.contains(&username.to_lowercase().as_str())
}

pub fn normalize(raw_value: &str) -> Option<String> {
    let unprefixed = without_link_prefix(raw_value.trim());
    let value = first_path_segment(&unprefixed);
    if NUMERIC_ID.is_match(value) {
        return Some(value.to_owned());
    }
    let username = value.strip_prefix('@').unwrap_or(value);
    is_public_username(username).then(|| format!("@{username}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_links_usernames_and_ids() {
        assert_eq!(
            normalize("https://t.me/iskra_demo_cards_bot/start"),
            Some("@iskra_demo_cards_bot".to_owned())
        );
        assert_eq!(normalize("@IskraDemoBot"), Some("@IskraDemoBot".to_owned()));
        assert_eq!(normalize("-1001234567"), Some("-1001234567".to_owned()));
        assert_eq!(normalize("t.me/joinchat/abc"), None);
        assert_eq!(normalize("ab"), None);
    }

    #[test]
    fn numeric_id_requires_digits() {
        assert_eq!(normalize(" 123456 ").as_deref(), Some("123456"));
        assert_eq!(normalize("12a456"), None);
        assert_eq!(normalize("1234"), None);
    }
}
