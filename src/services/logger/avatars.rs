use paperplane::types::Message;

use crate::state::snapshot::ChatPhotoState;
use crate::telegram::photos;

pub const OLD_AVATAR_CAPTION: &str =
    "<tg-emoji emoji-id=\"5382205393302756700\">🖼</tg-emoji> <b>Старая аватарка</b>";
pub const NEW_AVATAR_CAPTION: &str =
    "<tg-emoji emoji-id=\"5382205393302756700\">🖼</tg-emoji> <b>Новая аватарка</b>";

pub fn extract_chat_photo(message: &Message) -> Option<ChatPhotoState> {
    if message.delete_chat_photo {
        return Some(ChatPhotoState::default());
    }
    let largest = photos::largest(&message.new_chat_photo)?;
    Some(ChatPhotoState {
        file_id: Some(largest.file_id.clone()),
        file_unique_id: Some(largest.file_unique_id.clone()),
    })
}
