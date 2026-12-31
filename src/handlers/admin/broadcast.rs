use paperplane::types::Message;

use super::screen::Screen;
use crate::app::App;
use crate::error::Result;
use crate::handlers::states::AdminForm;
use crate::services::broadcast::{
    BroadcastButton, BroadcastDraft, BroadcastMedia, strip_first_custom_emoji,
};
use crate::telegram::delivery::CAPTION_LIMIT;
use crate::telegram::photos;
use crate::telegram::screen_media::ScreenMedia;
use crate::ui::actions::BroadcastStyle;
use crate::ui::admin_texts as texts;
use crate::ui::keyboards;
use crate::util::url_rules::is_supported_button_url;

fn media_of(message: &Message) -> Option<(BroadcastMedia, String)> {
    if let Some(photo) = photos::largest(&message.photo) {
        return Some((BroadcastMedia::Photo, photo.file_id.clone()));
    }
    if let Some(video) = &message.video {
        return Some((BroadcastMedia::Video, video.file_id.clone()));
    }
    message
        .animation
        .as_ref()
        .map(|animation| (BroadcastMedia::Animation, animation.file_id.clone()))
}

pub async fn start(screen: &Screen<'_>) -> Result<()> {
    screen.form.clear().await?;
    screen
        .prompt(
            AdminForm::BroadcastText,
            texts::BROADCAST_STEP1,
            keyboards::admin::broadcast_step(),
        )
        .await
}

pub async fn receive_text(screen: &Screen<'_>, message: &Message) -> Result<()> {
    let text = message.text.clone().or_else(|| message.caption.clone());
    let entities = if message.entities.is_empty() {
        message.caption_entities.clone()
    } else {
        message.entities.clone()
    };
    screen
        .form
        .update(move |draft| {
            draft.broadcast = BroadcastDraft {
                text,
                entities,
                ..BroadcastDraft::default()
            }
        })
        .await?;
    screen
        .ask(
            AdminForm::BroadcastMedia,
            texts::BROADCAST_STEP2,
            Some(keyboards::admin::broadcast_media_step()),
        )
        .await
}

pub async fn receive_media(screen: &Screen<'_>, message: &Message) -> Result<()> {
    let Some(media) = media_of(message) else {
        return Ok(());
    };
    let text_length = screen
        .form
        .data()
        .await?
        .broadcast
        .text
        .map_or(0, |text| text.chars().count());
    if text_length > CAPTION_LIMIT {
        return screen
            .send(texts::BROADCAST_CAPTION_TOO_LONG, None)
            .await
            .map(drop);
    }
    screen
        .form
        .update(move |draft| draft.broadcast.media = Some(media))
        .await?;
    screen
        .ask(
            AdminForm::BroadcastButtonChoice,
            texts::BROADCAST_STEP3,
            Some(keyboards::admin::broadcast_button_choice()),
        )
        .await
}

pub async fn skip_media(screen: &Screen<'_>) -> Result<()> {
    screen
        .form
        .update(|draft| draft.broadcast.media = None)
        .await?;
    screen
        .prompt(
            AdminForm::BroadcastButtonChoice,
            texts::BROADCAST_STEP3,
            keyboards::admin::broadcast_button_choice(),
        )
        .await
}

pub async fn add_button(screen: &Screen<'_>) -> Result<()> {
    screen
        .prompt(
            AdminForm::BroadcastButtonText,
            texts::BROADCAST_STEP4,
            keyboards::admin::broadcast_step(),
        )
        .await
}

pub async fn receive_button_text(screen: &Screen<'_>, message: &Message) -> Result<()> {
    let (text, emoji_id) = strip_first_custom_emoji(
        message.text.as_deref().unwrap_or_default(),
        &message.entities,
    );
    if text.is_empty() && emoji_id.is_none() {
        return screen
            .send(texts::BROADCAST_EMPTY_BUTTON, None)
            .await
            .map(drop);
    }
    let button = BroadcastButton {
        text,
        emoji_id,
        ..BroadcastButton::default()
    };
    screen
        .form
        .update(move |draft| draft.broadcast.button = Some(button))
        .await?;
    screen
        .ask(
            AdminForm::BroadcastButtonUrl,
            texts::BROADCAST_STEP5,
            Some(keyboards::admin::broadcast_step()),
        )
        .await
}

pub async fn skip_button(screen: &Screen<'_>) -> Result<()> {
    screen
        .form
        .update(|draft| draft.broadcast.button = None)
        .await?;
    show_preview(screen).await
}

pub async fn receive_button_url(screen: &Screen<'_>, message: &Message) -> Result<()> {
    let url = message
        .text
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_owned();
    if !is_supported_button_url(&url) {
        return screen
            .send(texts::BROADCAST_INVALID_URL, None)
            .await
            .map(drop);
    }
    screen
        .form
        .update(move |draft| {
            if let Some(button) = draft.broadcast.button.as_mut() {
                button.url = Some(url);
            }
        })
        .await?;
    screen
        .ask(
            AdminForm::BroadcastButtonStyle,
            texts::BROADCAST_STEP6,
            Some(keyboards::admin::broadcast_styles()),
        )
        .await
}

pub async fn choose_style(screen: &Screen<'_>, style: BroadcastStyle) -> Result<()> {
    let stored = style.stored_key().map(str::to_owned);
    screen
        .form
        .update(move |draft| {
            if let Some(button) = draft.broadcast.button.as_mut() {
                button.style = stored;
            }
        })
        .await?;
    show_preview(screen).await
}

async fn show_preview(screen: &Screen<'_>) -> Result<()> {
    screen.send(texts::BROADCAST_PREVIEW, None).await?;
    let draft = screen.form.data().await?.broadcast;
    if let Err(error) = screen
        .app
        .features
        .broadcaster
        .deliver(screen.chat_id(), &draft)
        .await
    {
        tracing::warn!("Broadcast preview failed: {error}");
        screen.form.clear().await?;
        return screen
            .send_with_back(&texts::broadcast_preview_failed(&error.to_string()))
            .await;
    }
    screen
        .ask(
            AdminForm::BroadcastConfirmation,
            texts::BROADCAST_CONFIRM,
            Some(keyboards::admin::broadcast_confirm()),
        )
        .await
}

pub async fn confirm(screen: &Screen<'_>) -> Result<()> {
    let draft = screen.form.data().await?.broadcast;
    screen.form.clear().await?;
    let status = screen.send(texts::BROADCAST_STARTED, None).await?;
    let app = screen.app.clone();
    screen
        .app
        .core
        .tasks
        .spawn("broadcast", async move { run(app, draft, status).await });
    Ok(())
}

async fn run(app: App, draft: BroadcastDraft, status: Message) -> Result<()> {
    let report = app.features.broadcaster.run(&draft).await?;
    let text = texts::broadcast_done(report.success, report.failed, report.skipped_banned);
    let markup = Some(keyboards::admin::back_to_panel());
    app.core
        .delivery
        .replace_message(&status, &text, Some(ScreenMedia::Admin), markup)
        .await
        .map(drop)
}
