use paperplane::Fsm;
use paperplane::types::{InlineKeyboardMarkup, Message};
use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::error::Result;
use crate::handlers::states::AdminForm;
use crate::services::broadcast::BroadcastDraft;
use crate::telegram::screen_media::ScreenMedia;
use crate::ui::keyboards;

const MEDIA: Option<ScreenMedia> = Some(ScreenMedia::Admin);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AdminDraft {
    pub ban_target: Option<String>,
    pub ban_reason: Option<String>,
    pub broadcast: BroadcastDraft,
}

pub type Form = Fsm<AdminForm, AdminDraft>;

pub struct Screen<'a> {
    pub app: &'a App,
    pub message: &'a Message,
    pub form: &'a Form,
}

impl Screen<'_> {
    pub fn chat_id(&self) -> i64 {
        self.message.chat.id.0
    }

    pub async fn send(&self, text: &str, markup: Option<InlineKeyboardMarkup>) -> Result<Message> {
        self.app
            .core
            .delivery
            .send_screen(self.chat_id(), text, MEDIA, markup)
            .await
    }

    pub async fn send_with_back(&self, text: &str) -> Result<()> {
        self.send(text, Some(keyboards::admin::back_to_panel()))
            .await
            .map(drop)
    }

    pub async fn replace(
        &self,
        text: &str,
        markup: Option<InlineKeyboardMarkup>,
    ) -> Result<Message> {
        self.app
            .core
            .delivery
            .replace_message(self.message, text, MEDIA, markup)
            .await
    }

    pub async fn prompt(
        &self,
        state: AdminForm,
        text: &str,
        markup: InlineKeyboardMarkup,
    ) -> Result<()> {
        self.form.set(state).await?;
        self.replace(text, Some(markup)).await.map(drop)
    }

    pub async fn ask(
        &self,
        state: AdminForm,
        text: &str,
        markup: Option<InlineKeyboardMarkup>,
    ) -> Result<()> {
        self.form.set(state).await?;
        self.send(text, markup).await.map(drop)
    }
}
