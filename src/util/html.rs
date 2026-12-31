use std::sync::LazyLock;

use paperplane::FormattedText;
use paperplane::types::MessageEntity;
use paperplane::utils::StyledText;
use regex::Regex;

const MAX_ENTITY_SPAN: usize = 12;
const URL_SAFE: &[u8] = b"/*-_.~";

static HTML_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<[^>]+>").expect("valid tag pattern"));
static MULTI_NEWLINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\n{3,}").expect("valid newline pattern"));

pub fn quote(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            other => escaped.push(other),
        }
    }
    escaped
}

pub fn url_quote(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || URL_SAFE.contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(char::from(HEX[usize::from(byte >> 4)]));
            encoded.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
    }
    encoded
}

pub fn unescape(value: &str) -> String {
    if !value.contains('&') {
        return value.to_owned();
    }
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let candidate = &rest[start + 1..];
        let resolved = candidate
            .bytes()
            .take(MAX_ENTITY_SPAN)
            .position(|byte| byte == b';')
            .and_then(|end| resolve_entity(&candidate[..end]).map(|text| (text, end)));
        match resolved {
            Some((text, end)) => {
                out.push(text);
                rest = &candidate[end + 1..];
            }
            None => {
                out.push('&');
                rest = candidate;
            }
        }
    }
    out.push_str(rest);
    out
}

fn resolve_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some('\u{a0}'),
        _ => numeric_entity(entity),
    }
}

fn numeric_entity(entity: &str) -> Option<char> {
    let digits = entity.strip_prefix('#')?;
    let code_point = match digits.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
        None => digits.parse().ok()?,
    };
    char::from_u32(code_point)
}

pub fn strip_tags(text: &str) -> String {
    let with_breaks = text
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("</blockquote>", "\n");
    let plain = unescape(&HTML_TAG.replace_all(&with_breaks, ""));
    MULTI_NEWLINE.replace_all(&plain, "\n\n").trim().to_owned()
}

pub fn render_entities(text: &str, entities: &[MessageEntity]) -> String {
    if entities.is_empty() {
        return quote(text);
    }
    StyledText::try_from(FormattedText::with_entities(text, entities.iter().cloned()))
        .map(|styled| paperplane::utils::html::render(&styled))
        .unwrap_or_else(|_| quote(text))
}

fn clip_entity(entity: &MessageEntity, limit: i64) -> Option<MessageEntity> {
    let end = (entity.offset + entity.length).min(limit);
    (entity.offset < end).then(|| {
        let mut clipped = entity.clone();
        clipped.length = end - entity.offset;
        clipped
    })
}

pub fn render_entities_clipped(text: &str, entities: &[MessageEntity], max_chars: usize) -> String {
    let Some((cut, _)) = text.char_indices().nth(max_chars) else {
        return render_entities(text, entities);
    };
    let head = &text[..cut];
    let limit = i64::try_from(crate::util::text::utf16_len(head)).unwrap_or(i64::MAX);
    let clipped: Vec<MessageEntity> = entities
        .iter()
        .filter_map(|entity| clip_entity(entity, limit))
        .collect();
    format!("{}…", render_entities(head, &clipped))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quote_escapes_markup_characters_only() {
        assert_eq!(quote("a<b>&\"c\""), "a&lt;b&gt;&amp;\"c\"");
    }

    #[test]
    fn unescape_resolves_named_and_numeric_entities() {
        assert_eq!(
            unescape("&lt;b&gt; &#65;&#x42; &bogus; &"),
            "<b> AB &bogus; &"
        );
    }

    #[test]
    fn strip_tags_keeps_text_and_line_breaks() {
        assert_eq!(
            strip_tags("<b>hi</b><br>there<blockquote>q</blockquote>"),
            "hi\nthereq"
        );
    }

    #[test]
    fn clipped_render_cuts_text_and_entities() {
        let entity = MessageEntity::new(paperplane::types::MessageEntityType::Bold, 0, 5);
        assert_eq!(
            render_entities_clipped("hello world", &[entity], 3),
            "<b>hel</b>…"
        );
        assert_eq!(render_entities_clipped("hi", &[], 3), "hi");
    }

    #[test]
    fn url_quote_encodes_unicode_and_preserves_safe_characters() {
        assert_eq!(url_quote("имя user"), "%D0%B8%D0%BC%D1%8F%20user");
        assert_eq!(url_quote("a/b+%~-._*"), "a/b%2B%25~-._*");
    }
}
