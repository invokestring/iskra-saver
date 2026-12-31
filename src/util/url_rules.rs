use url::Url;

const TELEGRAM_DEEP_LINK_PREFIX: &str = "tg://";
const HTTP_PREFIXES: [&str; 2] = ["http://", "https://"];
const ILLEGAL_URI_CHARACTERS: &str = r#" <>"{}|\^`"#;

pub fn is_supported_button_url(value: &str) -> bool {
    value.starts_with(TELEGRAM_DEEP_LINK_PREFIX) || is_http_url_with_authority(value)
}

fn has_illegal_characters(value: &str) -> bool {
    value.chars().any(|character| {
        ILLEGAL_URI_CHARACTERS.contains(character)
            || character.is_whitespace()
            || character.is_control()
    })
}

fn is_http_url_with_authority(value: &str) -> bool {
    HTTP_PREFIXES.iter().any(|prefix| value.starts_with(prefix))
        && !has_illegal_characters(value)
        && Url::parse(value).is_ok_and(|url| url.host_str().is_some_and(|host| !host.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_http_and_tg_links_only() {
        assert!(is_supported_button_url("https://t.me/example"));
        assert!(is_supported_button_url("tg://resolve?domain=x"));
        assert!(!is_supported_button_url("https://bad host"));
        assert!(!is_supported_button_url("ftp://x"));
        assert!(!is_supported_button_url(""));
    }
}
