const APP_NAME: &str = "Iskra Saver";
const BUILD_DATE: &str = "08122026";
const ACCENT_RGB: (u8, u8, u8) = (0x91, 0x9A, 0xFF);
const BANNER_WIDTH: usize = 44;
const FALLBACK_COLUMNS: usize = 80;

pub fn enable_colors() {
    if let Err(error) = enable_ansi_support::enable_ansi_support() {
        tracing::debug!("Virtual terminal processing could not be enabled: {error}");
    }
}

struct Line {
    plain: String,
    rendered: String,
}

impl Line {
    fn same(text: &str) -> Self {
        Self {
            plain: text.to_owned(),
            rendered: text.to_owned(),
        }
    }

    fn labelled(label: &str, value: &str) -> Self {
        Self {
            plain: format!("{label}{value}"),
            rendered: format!("{label}{}", accent(value)),
        }
    }

    fn framed(&self) -> String {
        let padding = BANNER_WIDTH.saturating_sub(self.plain.chars().count());
        let left = padding / 2;
        format!(
            "│{}{}{}│",
            " ".repeat(left),
            self.rendered,
            " ".repeat(padding - left)
        )
    }
}

fn accent(value: &str) -> String {
    let (red, green, blue) = ACCENT_RGB;
    format!("\x1b[38;2;{red};{green};{blue}m{value}\x1b[0m")
}

pub fn startup_banner(users_count: usize) -> String {
    let border = "─".repeat(BANNER_WIDTH);
    let body = [
        Line::labelled(&format!(">_ {APP_NAME} "), &format!("(v{BUILD_DATE})")),
        Line::same(""),
        Line::labelled("", &format!("(#{BUILD_DATE})")),
        Line::labelled("Users: ", &users_count.to_string()),
        Line::labelled("Mode: ", "direct polling"),
    ];
    let columns =
        terminal_size::terminal_size().map_or(FALLBACK_COLUMNS, |(width, _)| usize::from(width.0));
    let indent = " ".repeat(columns.saturating_sub(BANNER_WIDTH + 2) / 2);
    std::iter::once(format!("╭{border}╮"))
        .chain(body.iter().map(Line::framed))
        .chain(std::iter::once(format!("╰{border}╯")))
        .map(|line| format!("{indent}{line}"))
        .collect::<Vec<_>>()
        .join("\n")
}
