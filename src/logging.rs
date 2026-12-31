use std::io::{self, Write};
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use file_rotate::compression::Compression;
use file_rotate::suffix::AppendCount;
use file_rotate::{ContentLimit, FileRotate};
use regex::Regex;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;

use crate::config::{LOG_FILE_BYTES, LOG_FILE_COUNT};
use crate::error::{Error, Result};

const LOG_FILE_NAME: &str = "bot.log";
const DEFAULT_DIRECTIVES: &str =
    "info,paperplane=warn,grammers=warn,tarant=warn,reqwest=warn,hyper=warn";

static REDACTIONS: LazyLock<[(Regex, &'static str); 5]> = LazyLock::new(|| {
    [
        (
            Regex::new(r"\d{5,12}:[A-Za-z0-9_-]{30,}").expect("valid token pattern"),
            "[bot-token]",
        ),
        (
            Regex::new(r"\b[0-9A-Fa-f]{32}(?:[0-9A-Fa-f]{32})?\b").expect("valid hex pattern"),
            "[hex-secret]",
        ),
        (
            Regex::new(r"[A-Za-z0-9+/_=-]{200,}").expect("valid session pattern"),
            "[session]",
        ),
        (
            Regex::new(r"(?i)(?:https?://t\.me/|@)[a-z][a-z0-9_]{3,31}\b")
                .expect("valid username pattern"),
            "[username]",
        ),
        (
            Regex::new(r"(?:\+|-?\b)[0-9]{6,20}\b").expect("valid identifier pattern"),
            "[id]",
        ),
    ]
});

static LINE_BREAKS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("[\r\n\u{2028}\u{2029}]+").expect("valid line break pattern"));

pub fn redact(text: &str) -> String {
    REDACTIONS
        .iter()
        .fold(text.to_owned(), |current, (pattern, replacement)| {
            pattern.replace_all(&current, *replacement).into_owned()
        })
}

fn single_line(text: &str) -> String {
    LINE_BREAKS.replace_all(text.trim_end(), " | ").into_owned()
}

#[derive(Clone)]
struct Sinks {
    file: Arc<Mutex<FileRotate<AppendCount>>>,
}

impl Sinks {
    fn emit(&self, line: &str) {
        let line = format!("{}\n", redact(&single_line(line)));
        let mut stdout = io::stdout().lock();
        if let Err(error) = stdout.write_all(line.as_bytes()) {
            eprintln!("console log write failed: {error}");
        }
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(error) = file.write_all(line.as_bytes()).and_then(|()| file.flush()) {
            eprintln!("log file write failed: {error}");
        }
    }
}

struct EventWriter {
    sinks: Sinks,
    buffer: Vec<u8>,
}

impl Write for EventWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.buffer.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for EventWriter {
    fn drop(&mut self) {
        if !self.buffer.is_empty() {
            self.sinks.emit(&String::from_utf8_lossy(&self.buffer));
        }
    }
}

impl<'a> MakeWriter<'a> for Sinks {
    type Writer = EventWriter;

    fn make_writer(&'a self) -> Self::Writer {
        EventWriter {
            sinks: self.clone(),
            buffer: Vec::with_capacity(256),
        }
    }
}

pub fn init(logs_dir: &Path) -> Result<()> {
    std::fs::create_dir_all(logs_dir)?;
    let file = FileRotate::new(
        logs_dir.join(LOG_FILE_NAME),
        AppendCount::new(LOG_FILE_COUNT),
        ContentLimit::Bytes(LOG_FILE_BYTES),
        Compression::None,
        None,
    );
    let sinks = Sinks {
        file: Arc::new(Mutex::new(file)),
    };
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new(DEFAULT_DIRECTIVES))
        .with_ansi(false)
        .with_writer(sinks)
        .try_init()
        .map_err(|error| Error::invalid(format!("logging setup failed: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_tokens_hex_and_sessions() {
        let token = format!("1234567890:{}", "A".repeat(35));
        assert_eq!(
            redact(&format!("token {token} end")),
            "token [bot-token] end"
        );
        assert_eq!(
            redact(&format!("hash {}", "ab".repeat(16))),
            "hash [hex-secret]"
        );
        assert_eq!(redact(&"x".repeat(210)), "[session]");
    }

    #[test]
    fn hides_telegram_identifiers_in_diagnostics_without_losing_status_codes() {
        assert_eq!(
            redact(
                "user 12345678 in chat -1001234567890: @iskra_demo_lumi, +12025550142; error 429"
            ),
            "user [id] in chat [id]: [username], [id]; error 429"
        );
        assert_eq!(
            redact("profile https://t.me/iskra_demo_pix"),
            "profile [username]"
        );
    }

    #[test]
    fn collapses_line_breaks() {
        assert_eq!(single_line("a\nb\r\nc\n"), "a | b | c");
    }
}
