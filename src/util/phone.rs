use std::sync::LazyLock;

use regex::Regex;

pub const HIDDEN_DIGITS: &str = "••••••";
const VISIBLE_DIGITS: usize = 2;
const MIN_DIGITS: usize = 4;

static MASKED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"^\+?{HIDDEN_DIGITS}[0-9]{{2}}$")).expect("valid mask pattern")
});

pub fn mask(phone: &str) -> Option<String> {
    let value = phone.trim();
    if MASKED.is_match(value) {
        return Some(value.to_owned());
    }
    let digits: String = value.chars().filter(char::is_ascii_digit).collect();
    if digits.len() < MIN_DIGITS {
        return None;
    }
    let prefix = if value.starts_with('+') { "+" } else { "" };
    Some(format!(
        "{prefix}{HIDDEN_DIGITS}{}",
        &digits[digits.len() - VISIBLE_DIGITS..]
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_all_but_last_two_digits() {
        assert_eq!(mask("+1 202 555-0142").as_deref(), Some("+••••••42"));
        assert_eq!(mask("+••••••42").as_deref(), Some("+••••••42"));
        assert_eq!(mask("12"), None);
    }
}
