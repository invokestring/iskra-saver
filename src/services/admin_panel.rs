use std::fmt::Write;
use std::sync::Arc;

use crate::config;
use crate::db::Database;
use crate::error::Result;
use crate::models::user::UserProfile;
use crate::services::zones::OwnerZones;
use crate::state::connections::ConnectionRegistry;
use crate::telegram::delivery::Delivery;
use crate::ui::format::{self, DEFAULT_PERSON};
use crate::util::html;
use crate::util::time::Timestamp;

const CAPTION_LIMIT: usize = 900;
const USERS_FILE_NAME: &str = "users.txt";
const FILE_NOTE: &str = "\n\nПолный список — в файле ниже.";

pub struct PanelView {
    pub text: String,
    pub users_file: Option<Vec<u8>>,
    pub total_users: usize,
}

fn display_name(profile: &UserProfile) -> &str {
    profile
        .first_name
        .as_deref()
        .filter(|name| !name.is_empty())
        .unwrap_or(DEFAULT_PERSON)
}

fn caption(total: usize, lines: impl Iterator<Item = String>) -> (String, bool) {
    let mut text = format!("<b>Панель администратора</b>\n\nПользователей: <b>{total}</b>");
    let mut length = html::strip_tags(&text).chars().count();
    let with_note = CAPTION_LIMIT - FILE_NOTE.chars().count();
    let mut cut = text.len();
    for line in lines {
        length += 1 + html::strip_tags(&line).chars().count();
        if length > CAPTION_LIMIT {
            text.truncate(cut);
            text.push_str(FILE_NOTE);
            return (text, true);
        }
        text.push('\n');
        text.push_str(&line);
        if length <= with_note {
            cut = text.len();
        }
    }
    (text, false)
}

pub struct AdminPanel {
    pub db: Arc<Database>,
    pub connections: Arc<ConnectionRegistry>,
    pub zones: Arc<OwnerZones>,
    pub delivery: Arc<Delivery>,
}

impl AdminPanel {
    fn is_connected(&self, user_id: i64) -> bool {
        self.connections.has_active_connection(user_id)
    }

    fn user_line(&self, profile: &UserProfile) -> String {
        let label = match &profile.username {
            Some(username) => format!("@{}", html::quote(username)),
            None => format!("ID {}", profile.user_id),
        };
        let mut line = format!("<b>{}</b> · {label}", html::quote(display_name(profile)));
        if self.is_connected(profile.user_id) {
            line.push_str(" · подключён");
        }
        line
    }

    pub async fn build(&self) -> Result<PanelView> {
        let profiles = self.db.users.private_profiles().await?;
        let total_users = profiles.len();
        let (text, truncated) = caption(
            total_users,
            profiles.iter().map(|user| self.user_line(user)),
        );
        let users_file = if truncated {
            Some(self.users_file(&profiles).await)
        } else {
            None
        };
        Ok(PanelView {
            text,
            users_file,
            total_users,
        })
    }

    async fn users_file(&self, profiles: &[UserProfile]) -> Vec<u8> {
        let exported = self
            .zones
            .short_date(Some(Timestamp::now()), Some(config::get().admin_id))
            .await;
        let mut file = format!(
            "Пользователей: {}\nДата выгрузки: {exported}\n\n",
            profiles.len()
        );
        for profile in profiles {
            file.push_str(display_name(profile));
            match &profile.username {
                Some(username) => write!(file, " | @{username}").unwrap(),
                None => file.push_str(" | без имени пользователя"),
            }
            write!(file, " | {}", profile.user_id).unwrap();
            if self.is_connected(profile.user_id) {
                file.push_str(" | подключён");
            }
            file.push('\n');
        }
        file.into_bytes()
    }

    pub async fn send_users_file(&self, chat_id: i64, view: PanelView) {
        let Some(payload) = view.users_file else {
            return;
        };
        let caption = format!("Всего пользователей: {}", view.total_users);
        if let Err(error) = self
            .delivery
            .send_document(chat_id, payload, USERS_FILE_NAME, &caption)
            .await
        {
            tracing::warn!("Failed to send the admin user list: {error}");
        }
    }

    fn profile_title(profile: &UserProfile) -> String {
        let name = match profile.username.as_deref() {
            Some(username) => format!(
                "<a href=\"https://t.me/{}\">@{}</a>",
                html::url_quote(username),
                html::quote(username)
            ),
            None => {
                let full = format::joined_name(
                    profile.first_name.as_deref().unwrap_or_default(),
                    profile.last_name.as_deref(),
                );
                match full.trim() {
                    "" => DEFAULT_PERSON.to_owned(),
                    name => html::quote(name),
                }
            }
        };
        format!("<b>{name}</b> · <code>{}</code>", profile.user_id)
    }

    pub async fn search_text(&self, query: &str) -> Result<String> {
        let Some(profile) = self.db.users.find(query).await?.filter(|profile| {
            profile.private_chat_id.is_some()
                || self.connections.has_saved_connection(profile.user_id)
        }) else {
            return Ok("Пользователь не найден.".to_owned());
        };
        let mut text = Self::profile_title(&profile);
        if self
            .db
            .bans
            .resolve_active(Some(profile.user_id), profile.username.as_deref())
            .await?
            .is_some()
        {
            text.push_str("\n<b>Пользователь заблокирован</b>");
        }
        let status = if self.is_connected(profile.user_id) {
            "подключён"
        } else {
            "не подключён"
        };
        let date = format::long_date(Some(profile.registered_at));
        write!(
            text,
            "\n\nВ боте с {date}\nTelegram Business: {status}\n\n<b>Команды</b>"
        )
        .unwrap();
        let stats = self.db.commands.stats(profile.user_id).await?;
        if stats.is_empty() {
            text.push_str("\nКоманд пока не было.");
        }
        for stat in stats {
            write!(
                text,
                "\n{}: <b>{}</b>",
                html::quote(&stat.command),
                stat.usage_count
            )
            .unwrap();
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_keeps_complete_names_and_reserves_the_file_note_only_on_overflow() {
        let (head, _) = caption(2, std::iter::empty());
        let space = CAPTION_LIMIT - html::strip_tags(&head).chars().count();
        let first = "<b>Луми &amp; Пикс</b>";
        let long = format!(
            "<b>{}</b>",
            "я".repeat(space - 2 - "Луми & Пикс".chars().count())
        );
        let (exact, truncated) = caption(2, [first.to_owned(), long.clone()].into_iter());
        assert!(!truncated);
        assert!(exact.ends_with(&long));
        let (overflow, truncated) =
            caption(3, [first.to_owned(), long, "Рэй".to_owned()].into_iter());
        assert!(truncated);
        let (head, _) = caption(3, std::iter::empty());
        assert_eq!(overflow, format!("{head}\n{first}{FILE_NOTE}"));
    }
}
