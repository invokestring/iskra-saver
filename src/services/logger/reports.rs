use crate::state::snapshot::MessageSnapshot;
use crate::ui::format::{self, TimeStyle};
use crate::util::html;
use crate::util::zone::Zone;

use super::snapshot::render;

const RICH_HTML_LIMIT: usize = 30_000;
const RICH_RESERVE: usize = 512;
const RICH_DELETED_ITEM_LIMIT: usize = 100;
const OPEN_DELETED_ITEMS: usize = 5;
const RICH_QUOTE_LIMIT: usize = 700;
const PREVIEW_LIMIT: usize = 5;
const PREVIEW_QUOTE_LIMIT: usize = 500;

pub struct BulkDeletionReport<'a> {
    pub headline: String,
    pub summary_lines: Vec<String>,
    pub snapshots: &'a [MessageSnapshot],
    pub date_line: String,
}

impl BulkDeletionReport<'_> {
    pub fn text(&self) -> String {
        let previews: Vec<String> = self
            .snapshots
            .iter()
            .take(PREVIEW_LIMIT)
            .map(|snapshot| {
                format!(
                    "<b>{}</b>: {}",
                    author(snapshot),
                    render::quote_text(Some(snapshot), PREVIEW_QUOTE_LIMIT)
                )
            })
            .collect();
        let mut preview = previews.join("\n\n");
        if self.snapshots.len() > PREVIEW_LIMIT {
            preview.push_str(&format!(
                "\n\nИ ещё сообщений: {}",
                self.snapshots.len() - PREVIEW_LIMIT
            ));
        }
        let mut lines = vec![format!("{}.\n", self.headline)];
        lines.extend(self.summary_lines.iter().cloned());
        lines.push(format!("<blockquote>{preview}</blockquote>\n"));
        lines.push(self.date_line.clone());
        lines.join("\n")
    }

    pub fn rich_html(&self, zone: Zone) -> String {
        let head = format!(
            "<h3>{}</h3><p>{}</p>",
            self.headline,
            self.summary_lines.join("<br>")
        );
        let footer = format!("<footer>{}</footer>", self.date_line);
        let budget = RICH_HTML_LIMIT.saturating_sub(head.len() + footer.len() + RICH_RESERVE);
        let items = fitting_items(self.snapshots, zone, budget);
        let omitted = self.snapshots.len() - items.len();
        let mut body = item_lists(&items);
        if omitted > 0 {
            body.push_str(&format!("<p>Не поместилось в отчёт: <b>{omitted}</b></p>"));
        }
        format!("{head}{body}{footer}")
    }
}

fn author(snapshot: &MessageSnapshot) -> String {
    html::quote(&format::first_name_of(Some(&snapshot.sender_name)))
}

fn deleted_item(snapshot: &MessageSnapshot, zone: Zone) -> String {
    let quote = render::quote_text(Some(snapshot), RICH_QUOTE_LIMIT).replace('\n', "<br>");
    let moment = format::time_html(Some(snapshot.date), zone, TimeStyle::DateTime);
    format!(
        "<li><p><b>{}</b> · {moment}</p><blockquote>{quote}</blockquote></li>",
        author(snapshot)
    )
}

fn fitting_items(snapshots: &[MessageSnapshot], zone: Zone, budget: usize) -> Vec<String> {
    let mut items = Vec::new();
    let mut used = 0;
    for snapshot in snapshots.iter().take(RICH_DELETED_ITEM_LIMIT) {
        let item = deleted_item(snapshot, zone);
        if used + item.len() > budget {
            break;
        }
        used += item.len();
        items.push(item);
    }
    items
}

fn item_lists(items: &[String]) -> String {
    let (shown, hidden) = items.split_at(items.len().min(OPEN_DELETED_ITEMS));
    let mut lists = format!("<ol>{}</ol>", shown.concat());
    if !hidden.is_empty() {
        lists.push_str(&format!(
            "<details><summary>Ещё сообщений: <b>{}</b></summary><ol start=\"{}\">{}</ol></details>",
            hidden.len(),
            OPEN_DELETED_ITEMS + 1,
            hidden.concat()
        ));
    }
    lists
}
