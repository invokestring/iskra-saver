use paperplane::types::InlineKeyboardMarkup;

use super::{LOCK_ICONS, Tone, action, back, markup, switch_label, toggle};
use crate::ui::actions::{StartAction, StickerAction};

pub fn menu(enabled: bool, skip_own: bool) -> InlineKeyboardMarkup {
    let (label, icon) = switch_label(
        skip_own,
        "Свои стикеры: не трогать",
        "Свои стикеры: удалять",
    );
    markup([
        toggle(
            enabled,
            StickerAction::Enable,
            StickerAction::Disable,
            &LOCK_ICONS,
        ),
        vec![action(
            label,
            StickerAction::SkipOwn,
            Some(icon),
            Tone::Plain,
        )],
        back(StartAction::Features),
    ])
}
