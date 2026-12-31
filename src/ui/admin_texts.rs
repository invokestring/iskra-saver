use std::fmt::Write;

use crate::util::html;

pub const SEARCH_PROMPT: &str = "Кого найти? Введите @username или Telegram ID.";
pub const BAN_TARGET_PROMPT: &str = "Кого заблокировать? Введите @username или Telegram ID.";
pub const UNBAN_TARGET_PROMPT: &str = "Кого разблокировать? Введите @username или Telegram ID.";
pub const BAN_REASON_PROMPT: &str = "Укажите причину блокировки.";
pub const BAN_DURATION_PROMPT: &str = "На какой срок? Выберите вариант или напишите свой.";
pub const BAN_DURATION_INVALID: &str = "Укажите срок, например <b>7 дней</b> или <b>навсегда</b>.";
pub const SHUTDOWN_PENDING: &str = "Бот выключится через 15 секунд. Ещё можно отменить.";
pub const SHUTDOWN_DONE: &str = "Бот выключен.";
pub const SHUTDOWN_CANCELLED: &str = "Выключение отменено.";
pub const BROADCAST_STEP1: &str = "Пришлите текст рассылки.";
pub const BROADCAST_STEP2: &str = "Прикрепите фото, видео или GIF либо нажмите «Пропустить».";
pub const BROADCAST_STEP3: &str = "Добавить кнопку со ссылкой?";
pub const BROADCAST_STEP4: &str = "Что написать на кнопке?";
pub const BROADCAST_STEP5: &str = "Пришлите ссылку для кнопки.";
pub const BROADCAST_STEP6: &str = "Выберите цвет кнопки.";
pub const BROADCAST_EMPTY_BUTTON: &str = "Введите текст кнопки.";
pub const BROADCAST_INVALID_URL: &str = "Ссылка должна начинаться с <code>https://</code>, <code>http://</code> или <code>tg://</code>.";
pub const BROADCAST_PREVIEW: &str = "<b>Так будет выглядеть рассылка:</b>";
pub const BROADCAST_CONFIRM: &str = "Отправить рассылку?";
pub const BROADCAST_STARTED: &str = "Отправляю сообщения…";
pub const BROADCAST_CAPTION_TOO_LONG: &str = "В подписи к вложению может быть до 1024 символов. Нажмите «Пропустить», чтобы отправить только текст, или начните заново с короткой подписью.";
pub const EXPIRED_STEP_ALERT: &str = "Эта кнопка устарела. Откройте /admin заново.";

pub fn ban_result(target: &str, reason: Option<&str>, length_label: &str) -> String {
    format!(
        "<b>Блокировка: {}</b>\nПричина: {}\nСрок: {}",
        html::quote(target),
        html::quote(reason.unwrap_or("не указана")),
        html::quote(length_label)
    )
}

pub fn unban_result(target: &str, was_banned: bool) -> String {
    let target = html::quote(target);
    if was_banned {
        format!("Блокировка снята: <b>{target}</b>.")
    } else {
        format!("У <b>{target}</b> нет активной блокировки.")
    }
}

pub fn broadcast_done(success: usize, failed: usize, skipped_banned: usize) -> String {
    let mut report = format!(
        "<b>Рассылка завершена</b>\n\nДоставлено: <b>{success}</b>\nОшибок: <b>{failed}</b>"
    );
    if skipped_banned > 0 {
        write!(
            report,
            "\nПропущено из-за блокировки: <b>{skipped_banned}</b>"
        )
        .unwrap();
    }
    report
}

pub fn broadcast_preview_failed(reason: &str) -> String {
    format!(
        "Рассылка отменена: не удалось показать предпросмотр.\n\n<blockquote>{}</blockquote>",
        html::quote(reason)
    )
}
