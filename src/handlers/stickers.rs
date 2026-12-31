use std::fmt::Write;

use paperplane::filters::callback;
use paperplane::types::CallbackQuery;
use paperplane::{Ctx, Data, Fsm, HandlerResult, Router};

use super::guard;
use super::states::AutoResponderForm;
use crate::app::App;
use crate::error::Result;
use crate::models::sticker_cleaner::StickerCleanerSettings;
use crate::services::sticker_cleaner::EnableOutcome;
use crate::telegram::screen_media::ScreenMedia;
use crate::ui::actions::StickerAction;
use crate::ui::{keyboards, texts};

fn cleaner_text(settings: &StickerCleanerSettings, can_delete: bool) -> String {
    let mut text = format!(
        "{}\n\n<blockquote>Статус: <b>{}</b>\nСвои стикеры: <b>{}</b>",
        texts::STICKER_CLEANER_MENU_TEXT,
        texts::status(settings.enabled),
        if settings.skip_own {
            "оставлять"
        } else {
            "удалять"
        }
    );
    if settings.removed > 0 {
        write!(text, "\nУдалено: <b>{}</b>", settings.removed).unwrap();
    }
    text.push_str("</blockquote>");
    if !can_delete {
        text.push_str("\n\n");
        text.push_str(texts::STICKER_CLEANER_NO_RIGHTS_TEXT);
    }
    text
}

async fn show_menu(app: &App, query: &CallbackQuery) -> Result<()> {
    let Some(message) = guard::callback_message(query) else {
        return Ok(());
    };
    let cleaner = &app.features.cleaner;
    let owner = query.from.id.0;
    let settings = cleaner.settings(owner).await?;
    let text = cleaner_text(&settings, cleaner.owner_can_delete_messages(owner));
    let markup = keyboards::stickers::menu(settings.enabled, settings.skip_own);
    app.core
        .delivery
        .replace_message(message, &text, Some(ScreenMedia::Features), Some(markup))
        .await?;
    Ok(())
}

async fn answer(app: &App, query: &CallbackQuery, text: &str, alert: bool) -> Result<()> {
    app.core
        .delivery
        .answer_callback(&query.id, Some(text), alert)
        .await
}

async fn on_sticker_action(
    query: Ctx<CallbackQuery>,
    action: StickerAction,
    app: Data<App>,
    fsm: Fsm<AutoResponderForm>,
) -> HandlerResult {
    fsm.clear().await?;
    let Some(message) = guard::admit_callback(&app, &query).await? else {
        return Ok(());
    };
    let cleaner = &app.features.cleaner;
    let owner = query.from.id.0;
    match action {
        StickerAction::Menu => {
            show_menu(&app, &query).await?;
            guard::acknowledge(&app, &query).await?;
        }
        StickerAction::Enable => {
            let outcome = cleaner.enable(owner).await?;
            show_menu(&app, &query).await?;
            match outcome {
                EnableOutcome::Enabled => {
                    answer(&app, &query, "Чистка стикеров включена", false).await?
                }
                EnableOutcome::NoConnection => {
                    answer(
                        &app,
                        &query,
                        "Сначала подключите бизнес-бота в Telegram.",
                        true,
                    )
                    .await?;
                }
                EnableOutcome::NoDeleteRight => {
                    answer(&app, &query, "Нужны права на удаление сообщений.", true).await?
                }
            }
        }
        StickerAction::Disable => {
            cleaner.disable(owner).await?;
            show_menu(&app, &query).await?;
            answer(&app, &query, "Чистка стикеров выключена", false).await?;
        }
        StickerAction::SkipOwn => {
            let skip_own = cleaner.toggle_skip_own(owner).await?;
            show_menu(&app, &query).await?;
            answer(
                &app,
                &query,
                if skip_own {
                    "Свои стикеры остаются"
                } else {
                    "Свои тоже удаляем"
                },
                false,
            )
            .await?;
            let notice = if skip_own {
                texts::STICKER_CLEANER_SKIP_OWN_ON_TEXT
            } else {
                texts::STICKER_CLEANER_SKIP_OWN_OFF_TEXT
            };
            app.core
                .delivery
                .send_screen(message.chat.id.0, notice, None, None)
                .await?;
        }
    }
    Ok(())
}

pub fn router() -> Router {
    Router::new().callback_query(callback::<StickerAction>(), on_sticker_action)
}
