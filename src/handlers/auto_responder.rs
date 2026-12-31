use std::fmt::Write;

use paperplane::filters::{callback, chat_type};
use paperplane::types::{CallbackQuery, ChatType, InlineKeyboardMarkup, Message};
use paperplane::{Ctx, Data, Fsm, HandlerResult, Router, state};

use super::filters::is_not_command;
use super::guard;
use super::states::{self, AutoResponderForm};
use crate::app::App;
use crate::error::Result;
use crate::models::auto_responder::{AutoResponderRecord, ResponderContent};
use crate::services::auto_responder::parse_buttons;
use crate::telegram::delivery::CAPTION_LIMIT;
use crate::telegram::photos;
use crate::telegram::screen_media::ScreenMedia;
use crate::ui::actions::ResponderAction;
use crate::ui::{keyboards, texts};
use crate::util::{html, text};

type Form = Fsm<AutoResponderForm, ResponderContent>;

const MEDIA: Option<ScreenMedia> = Some(ScreenMedia::AutoResponder);
const PREVIEW_LIMIT: usize = 60;
const NOT_CONFIGURED_ALERT: &str = "Сначала добавьте сообщение для автоответа.";

fn extract_content(message: &Message) -> Option<ResponderContent> {
    if message.video.is_some() || message.video_note.is_some() {
        return None;
    }
    let with_media = |kind: &str, file_id: String| ResponderContent {
        text: message.caption.clone(),
        entities: message.caption_entities.clone(),
        media_kind: Some(kind.to_owned()),
        media_file_id: Some(file_id),
        buttons: Vec::new(),
    };
    if let Some(photo) = photos::largest(&message.photo) {
        return Some(with_media("photo", photo.file_id.clone()));
    }
    if let Some(animation) = &message.animation {
        return Some(with_media("animation", animation.file_id.clone()));
    }
    let text = message.text.clone()?;
    Some(ResponderContent {
        text: Some(text),
        entities: message.entities.clone(),
        ..ResponderContent::default()
    })
}

fn summary(settings: Option<&AutoResponderRecord>) -> String {
    let Some(settings) = settings.filter(|settings| settings.is_configured()) else {
        return format!("\n\n<blockquote>{NOT_CONFIGURED_ALERT}</blockquote>");
    };
    let mut text = format!(
        "\n\n<blockquote>Статус: <b>{}</b>",
        texts::status(settings.enabled)
    );
    if let Some(value) = settings.text.as_deref().filter(|value| !value.is_empty()) {
        let preview = text::truncate_plain(&value.replace('\n', " "), PREVIEW_LIMIT);
        text.push_str("\nТекст: <i>");
        text.push_str(&html::quote(&preview));
        text.push_str("</i>");
    }
    if let Some(kind) = settings.media_kind.as_deref() {
        text.push_str(if kind == "photo" {
            "\nВложение: <b>фото</b>"
        } else {
            "\nВложение: <b>GIF</b>"
        });
    }
    write!(
        text,
        "\nКнопок: <b>{}</b></blockquote>",
        settings.buttons().count()
    )
    .unwrap();
    text
}

fn menu_text(settings: Option<&AutoResponderRecord>) -> String {
    format!("{}{}", texts::AUTO_RESPONDER_MENU_TEXT, summary(settings))
}

pub(super) async fn send_menu(app: &App, owner: i64, chat: i64) -> Result<()> {
    let settings = app.features.responder.settings(owner).await?;
    send(
        app,
        chat,
        &menu_text(settings.as_ref()),
        Some(menu_keyboard(settings.as_ref())),
    )
    .await
}

fn menu_keyboard(settings: Option<&AutoResponderRecord>) -> InlineKeyboardMarkup {
    keyboards::auto_responder::menu(
        settings.is_some_and(|settings| settings.enabled),
        settings.is_some_and(AutoResponderRecord::is_configured),
    )
}

async fn send(
    app: &App,
    chat_id: i64,
    text: &str,
    markup: Option<InlineKeyboardMarkup>,
) -> Result<()> {
    app.core
        .delivery
        .send_screen(chat_id, text, MEDIA, markup)
        .await
        .map(drop)
}

async fn replace(
    app: &App,
    message: &Message,
    text: &str,
    markup: Option<InlineKeyboardMarkup>,
) -> Result<()> {
    app.core
        .delivery
        .replace_message(message, text, MEDIA, markup)
        .await
        .map(drop)
}

async fn ask_for_buttons(
    app: &App,
    message: &Message,
    form: &Form,
    replace_screen: bool,
) -> Result<()> {
    form.set(AutoResponderForm::Buttons).await?;
    let keyboard = Some(keyboards::auto_responder::skip(ResponderAction::NoButtons));
    if replace_screen {
        replace(app, message, texts::AUTO_RESPONDER_STEP3_TEXT, keyboard).await
    } else {
        send(
            app,
            message.chat.id.0,
            texts::AUTO_RESPONDER_STEP3_TEXT,
            keyboard,
        )
        .await
    }
}

async fn show_preview(app: &App, chat_id: i64, form: &Form) -> Result<()> {
    form.set(AutoResponderForm::Confirmation).await?;
    app.features
        .responder
        .send_preview(chat_id, &form.data().await?)
        .await?;
    send(
        app,
        chat_id,
        texts::AUTO_RESPONDER_PREVIEW_TEXT,
        Some(keyboards::auto_responder::preview()),
    )
    .await
}

async fn on_waiting_confirmation(message: Ctx<Message>, app: Data<App>) -> HandlerResult {
    if guard::admit_message(&app, &message).await? {
        let keyboard = Some(keyboards::auto_responder::preview());
        send(
            &app,
            message.chat.id.0,
            texts::AUTO_RESPONDER_PREVIEW_TEXT,
            keyboard,
        )
        .await?;
    }
    Ok(())
}

async fn on_message_input(message: Ctx<Message>, app: Data<App>, form: Form) -> HandlerResult {
    if !guard::admit_message(&app, &message).await? {
        return Ok(());
    }
    let chat_id = message.chat.id.0;
    let Some(content) = extract_content(&message) else {
        send(
            &app,
            chat_id,
            texts::AUTO_RESPONDER_UNSUPPORTED_MEDIA_TEXT,
            None,
        )
        .await?;
        return Ok(());
    };
    let has_media = content.media_kind.is_some();
    form.update(move |draft| *draft = content).await?;
    if has_media {
        ask_for_buttons(&app, &message, &form, false).await?;
        return Ok(());
    }
    form.set(AutoResponderForm::OptionalMedia).await?;
    let keyboard = Some(keyboards::auto_responder::skip(ResponderAction::NoMedia));
    send(&app, chat_id, texts::AUTO_RESPONDER_STEP2_TEXT, keyboard).await?;
    Ok(())
}

async fn on_optional_media(message: Ctx<Message>, app: Data<App>, form: Form) -> HandlerResult {
    if !guard::admit_message(&app, &message).await? {
        return Ok(());
    }
    let chat_id = message.chat.id.0;
    let Some(media) = extract_content(&message).filter(|content| content.media_kind.is_some())
    else {
        send(
            &app,
            chat_id,
            texts::AUTO_RESPONDER_STEP2_TEXT,
            Some(keyboards::auto_responder::skip(ResponderAction::NoMedia)),
        )
        .await?;
        return Ok(());
    };
    let draft = form.data().await?;
    if draft
        .text
        .as_deref()
        .map_or(0, |value| value.chars().count())
        > CAPTION_LIMIT
    {
        send(
            &app,
            chat_id,
            texts::AUTO_RESPONDER_CAPTION_TOO_LONG_TEXT,
            None,
        )
        .await?;
        return Ok(());
    }
    form.update(move |draft| {
        draft.media_kind = media.media_kind;
        draft.media_file_id = media.media_file_id;
    })
    .await?;
    ask_for_buttons(&app, &message, &form, false).await?;
    Ok(())
}

async fn on_buttons(message: Ctx<Message>, app: Data<App>, form: Form) -> HandlerResult {
    if !guard::admit_message(&app, &message).await? {
        return Ok(());
    }
    let chat_id = message.chat.id.0;
    let Some(buttons) = message.text.as_deref().and_then(parse_buttons) else {
        send(
            &app,
            chat_id,
            texts::AUTO_RESPONDER_INVALID_BUTTONS_TEXT,
            None,
        )
        .await?;
        return Ok(());
    };
    form.update(move |draft| draft.buttons = buttons).await?;
    show_preview(&app, chat_id, &form).await?;
    Ok(())
}

const fn clears_form(action: ResponderAction) -> bool {
    !matches!(
        action,
        ResponderAction::NoMedia
            | ResponderAction::NoButtons
            | ResponderAction::Confirm
            | ResponderAction::Cancel
    )
}

const fn required_state(action: ResponderAction) -> Option<AutoResponderForm> {
    match action {
        ResponderAction::NoMedia => Some(AutoResponderForm::OptionalMedia),
        ResponderAction::NoButtons => Some(AutoResponderForm::Buttons),
        ResponderAction::Confirm => Some(AutoResponderForm::Confirmation),
        _ => None,
    }
}

struct Press<'a> {
    app: &'a App,
    query: &'a CallbackQuery,
    message: &'a Message,
    form: &'a Form,
}

impl Press<'_> {
    fn owner(&self) -> i64 {
        self.query.from.id.0
    }

    async fn alert(&self, text: &str) -> Result<()> {
        self.app
            .core
            .delivery
            .answer_callback(&self.query.id, Some(text), true)
            .await
    }

    async fn settings(&self) -> Result<Option<AutoResponderRecord>> {
        self.app.features.responder.settings(self.owner()).await
    }

    async fn replace_with(&self, text: &str, settings: Option<&AutoResponderRecord>) -> Result<()> {
        replace(self.app, self.message, text, Some(menu_keyboard(settings))).await
    }

    async fn run(&self, action: ResponderAction) -> Result<bool> {
        let responder = &self.app.features.responder;
        match action {
            ResponderAction::Menu => {
                let settings = self.settings().await?;
                let text = menu_text(settings.as_ref());
                self.replace_with(&text, settings.as_ref()).await?;
            }
            ResponderAction::Preview => {
                let Some(settings) = self
                    .settings()
                    .await?
                    .filter(AutoResponderRecord::is_configured)
                else {
                    self.alert(NOT_CONFIGURED_ALERT).await?;
                    return Ok(false);
                };
                responder
                    .send_preview(self.message.chat.id.0, &settings.content())
                    .await?;
            }
            ResponderAction::Buttons => {
                let Some(settings) = self
                    .settings()
                    .await?
                    .filter(AutoResponderRecord::is_configured)
                else {
                    self.alert(NOT_CONFIGURED_ALERT).await?;
                    return Ok(false);
                };
                let content = settings.content();
                self.form.update(move |draft| *draft = content).await?;
                ask_for_buttons(self.app, self.message, self.form, true).await?;
            }
            ResponderAction::Enable | ResponderAction::Disable => {
                let enabled = action == ResponderAction::Enable;
                if enabled
                    && !self
                        .settings()
                        .await?
                        .is_some_and(|settings| settings.is_configured())
                {
                    send(
                        self.app,
                        self.message.chat.id.0,
                        texts::AUTO_RESPONDER_NOT_CONFIGURED_TEXT,
                        None,
                    )
                    .await?;
                    return Ok(true);
                }
                let Some(settings) = responder.set_enabled(self.owner(), enabled).await? else {
                    self.alert(NOT_CONFIGURED_ALERT).await?;
                    return Ok(false);
                };
                let text = if enabled {
                    texts::AUTO_RESPONDER_ENABLED_TEXT
                } else {
                    texts::AUTO_RESPONDER_DISABLED_TEXT
                };
                self.replace_with(text, Some(&settings)).await?;
            }
            ResponderAction::Setup => {
                self.form.set(AutoResponderForm::Message).await?;
                replace(
                    self.app,
                    self.message,
                    texts::AUTO_RESPONDER_STEP1_TEXT,
                    None,
                )
                .await?;
            }
            ResponderAction::NoMedia => {
                ask_for_buttons(self.app, self.message, self.form, true).await?
            }
            ResponderAction::NoButtons => {
                self.form.update(|draft| draft.buttons.clear()).await?;
                show_preview(self.app, self.message.chat.id.0, self.form).await?;
            }
            ResponderAction::Confirm => {
                let settings = responder
                    .save(self.owner(), &self.form.data().await?)
                    .await?;
                self.form.clear().await?;
                let text = format!(
                    "{}{}",
                    texts::AUTO_RESPONDER_SAVED_TEXT,
                    summary(Some(&settings))
                );
                self.replace_with(&text, Some(&settings)).await?;
            }
            ResponderAction::Cancel => {
                self.form.clear().await?;
                let settings = self.settings().await?;
                self.replace_with(texts::AUTO_RESPONDER_CANCELLED_TEXT, settings.as_ref())
                    .await?;
            }
        }
        Ok(true)
    }
}

async fn on_responder_action(
    query: Ctx<CallbackQuery>,
    action: ResponderAction,
    app: Data<App>,
    form: Form,
) -> HandlerResult {
    if let Some(expected) = required_state(action)
        && states::current(&form).await? != Some(expected)
    {
        guard::acknowledge(&app, &query).await?;
        return Ok(());
    }
    if clears_form(action) {
        form.clear().await?;
    }
    let Some(message) = guard::admit_callback(&app, &query).await? else {
        return Ok(());
    };
    let press = Press {
        app: &app,
        query: &query,
        message,
        form: &form,
    };
    if press.run(action).await? {
        guard::acknowledge(&app, &query).await?;
    }
    Ok(())
}

pub fn router() -> Router {
    let input = || chat_type(ChatType::Private) & is_not_command;
    Router::new()
        .message(
            state(AutoResponderForm::Confirmation) & input(),
            on_waiting_confirmation,
        )
        .message(
            state(AutoResponderForm::Message) & input(),
            on_message_input,
        )
        .message(
            state(AutoResponderForm::OptionalMedia) & input(),
            on_optional_media,
        )
        .message(state(AutoResponderForm::Buttons) & input(), on_buttons)
        .callback_query(callback::<ResponderAction>(), on_responder_action)
}
