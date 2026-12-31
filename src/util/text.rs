const ELLIPSIS: char = '…';
const ABSENT: &str = "-";
const LOG_MAX_CHARS: usize = 64;
const LOG_TAIL_CHARS: usize = 4;

fn is_bidi_control(code_point: u32) -> bool {
    matches!(code_point, 0x200E | 0x200F | 0x202A..=0x202E | 0x2066..=0x2069)
}

fn is_plain(character: char) -> bool {
    !character.is_control() && !is_bidi_control(u32::from(character))
}

pub fn plain(value: &str, max_chars: usize) -> String {
    value
        .chars()
        .filter(|character| is_plain(*character))
        .take(max_chars)
        .collect()
}

pub fn truncate_plain(text: &str, limit: usize) -> String {
    let normalized = text.trim();
    if normalized.chars().count() <= limit {
        return normalized.to_owned();
    }
    if limit <= 1 {
        return normalized.chars().take(limit).collect();
    }
    let head: String = normalized.chars().take(limit - 1).collect();
    format!("{}{ELLIPSIS}", head.trim_end())
}

pub fn utf16_to_byte_index(text: &str, units: usize) -> usize {
    let mut seen = 0;
    for (index, character) in text.char_indices() {
        if seen >= units {
            return index;
        }
        seen += character.len_utf16();
    }
    text.len()
}

pub fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

pub fn log_clean(value: Option<&str>) -> String {
    value.map_or_else(|| ABSENT.to_owned(), |text| plain(text, LOG_MAX_CHARS))
}

pub fn log_tail(value: Option<&str>) -> String {
    let Some(text) = value else {
        return ABSENT.to_owned();
    };
    let cleaned: Vec<char> = text
        .chars()
        .filter(|character| is_plain(*character))
        .collect();
    let tail: String = cleaned[cleaned.len().saturating_sub(LOG_TAIL_CHARS)..]
        .iter()
        .collect();
    format!("{ELLIPSIS}{tail}")
}

pub fn normalize_folded(text: &str) -> String {
    text.to_lowercase().replace('ё', "е")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_plain_adds_ellipsis() {
        assert_eq!(truncate_plain("  hello world  ", 6), "hello…");
        assert_eq!(truncate_plain("short", 10), "short");
    }

    #[test]
    fn plain_drops_controls_and_bidi() {
        assert_eq!(plain("a\u{202E}b\nc", 10), "abc");
    }

    #[test]
    fn log_tail_keeps_last_characters() {
        assert_eq!(log_tail(Some("abcdefgh")), "…efgh");
        assert_eq!(log_tail(None), "-");
    }
}
