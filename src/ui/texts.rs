pub const UNKNOWN_TEXT: &str = "Не понял сообщение. Открыть меню — /start, справку — /help.";

pub const HELP_TEXT: &str = "<b>В подключённом чате</b>\n\n\
<code>$mute</code> — удалять новые сообщения собеседника. Повторите команду, чтобы остановить удаление.\n\n\
<code>$zaebu</code> — запустить счёт от 1 до 67 по кругу.\n\n\
<code>$stopzaebu</code> — остановить счёт в этом чате.\n\n\
<b>В чате с ботом</b>\n\n/start — меню и подключение.\n/privacy — срок хранения и удаление данных.";

pub const PREMIUM_EXPIRED_TEXT: &str = "Подписка Telegram Premium закончилась. Бот по-прежнему подключён. Изменить список чатов или отключить бота можно в настройках Telegram.";

pub const REQUIRED_SUBSCRIPTION_TEXT: &str =
    "Подпишитесь на канал, затем вернитесь сюда и отправьте /start.";

pub const START_TEXT_TEMPLATE: &str = "Привет, <b>{first_name}</b>!\n\n\
Если собеседник изменит или удалит сообщение, я пришлю уведомление сюда. Вы сами выбираете чаты в Telegram.\n\n\
Для этого я храню входящие сообщения в памяти. Предупредите об этом собеседников. В /privacy можно задать срок хранения или очистить кеш.\n\n\
Для подключения нажмите «Инструкция».";

pub const START_INSTRUCTION_TEXT: &str = "<b>Как подключить Iskra Saver</b>\n\n\
Откройте настройки Telegram. В зависимости от версии приложения нужный раздел может быть в одном из двух мест:\n\n\
<blockquote>Настройки → Telegram для бизнеса → Чат-боты\n\nПрофиль → Изменить → Автоматизация</blockquote>\n\n\
Добавьте <code>@{bot_username}</code> и выберите чаты. Если нужного раздела нет, обновите Telegram.\n\n\
Разрешите боту отвечать, если нужен автоответчик, удалять сообщения — для чистки стикеров, менять имя — для тайм-статуса.\n\n\
Уведомления о правках и удалениях начнут приходить после подключения. Остальные функции включаются в разделе «Модули».";

pub const FEATURES_MENU_TEXT: &str = "<b>Модули</b>\n\nЧто хотите настроить?";

pub const fn status(enabled: bool) -> &'static str {
    if enabled {
        "включён"
    } else {
        "выключен"
    }
}

pub const TIMER_MENU_TEXT: &str =
    "<b>Тайм-статус</b>\n\nДобавляет к имени местное время. Например: <b>Нова [17:49]</b>.";

pub const TIMER_SETUP_TIMEZONE_TEXT: &str = "<b>Тайм-статус · 1 из 3</b>\n\n\
Укажите город, часовой пояс или разницу с Москвой. Например: <code>Москва</code>, <code>Europe/Moscow</code> или <code>+2</code>, если у вас на два часа больше.";

pub const TIMER_SETUP_FORMAT_TEXT: &str = "<b>Тайм-статус · 2 из 3</b>\n\n\
Выберите формат времени. Слева — 24-часовой, справа — 12-часовой.";

pub const TIMER_SETUP_POSITION_TEXT: &str =
    "<b>Тайм-статус · 3 из 3</b>\n\nГде в имени показывать время?";

pub const TIMER_CONFIGURED_TEXT: &str =
    "Настройки сохранены. Чтобы показать время в имени, нажмите «Включить».";

pub const TIMER_NOT_CONFIGURED_TEXT: &str = "Сначала настройте тайм-статус.";

pub const TIMER_INVALID_TIMEZONE_TEXT: &str = "Не узнаю этот часовой пояс. Попробуйте указать город или разницу с Москвой, например <code>Москва</code> или <code>+2</code>.";

pub const TIMER_ENABLE_REQUIRES_CONNECTION_TEXT: &str = "Сначала подключите бота в Telegram.";

pub const TIMER_ENABLE_REQUIRES_RIGHTS_TEXT: &str = "Разрешите боту менять имя аккаунта.";

pub const ONLINER_MENU_TEXT: &str = "<b>Онлайнер</b>\n\n\
Поддерживает статус «в сети». Для этого нужен отдельный вход в Telegram. Сессия сохраняется на сервере и даёт доступ к аккаунту. Подключайте только бота, которому доверяете.";

pub const ONLINER_SETUP_PHONE_TEXT: &str = "<b>Подключение аккаунта</b>\n\n\
Номер телефона указывается с кодом страны, например <code>+12025550142</code>. Вход создаёт отдельную сессию Telegram на сервере бота.";

pub const ONLINER_SETUP_CODE_TEXT: &str = "<b>Подключение аккаунта</b>\n\n\
Код входа в Telegram. Если вы не начинали вход, отмените его.";

pub const ONLINER_SETUP_PASSWORD_TEXT: &str = "<b>Подключение аккаунта</b>\n\n\
Включена двухэтапная проверка Telegram. Для входа нужен облачный пароль. Не передавайте его чужому боту.";

pub const ONLINER_CONFIG_ERROR_TEXT: &str = "На этом сервере не настроен вход в аккаунт.";

pub const ONLINER_AUTH_FAILED_TEXT: &str = "Не удалось войти в Telegram. Попробуйте ещё раз.";

pub const ONLINER_SAVED_TEXT: &str = "Онлайнер включён.";

pub const ACCOUNT_AUTHORIZED_TEXT: &str =
    "Аккаунт <b>{label}</b> подключён. Онлайнер можно включить отдельно.";

pub const ONLINER_CANCELLED_TEXT: &str = "Вход отменён.";

pub const ACCOUNT_NOT_AUTHORIZED_NOTE: &str =
    "\n\nДля отправки команд от вашего имени нажмите «Авторизовать аккаунт».";

pub const ACCOUNT_REQUIRED_TEXT: &str =
    "Сначала подключите аккаунт. Онлайнер и карточки используют одну сессию Telegram.";

pub const ACCOUNT_SHARED_TEXT: &str = "Аккаунт уже подключён. Повторно входить не нужно.";

pub const STICKER_CLEANER_MENU_TEXT: &str = "<b>Чистка стикеров</b>\n\n\
Удаляет новые стикеры в подключённых чатах. Свои можно оставить.";

pub const STICKER_CLEANER_NO_RIGHTS_TEXT: &str =
    "В настройках Telegram разрешите боту удалять сообщения.";

pub const STICKER_CLEANER_SKIP_OWN_ON_TEXT: &str = "Ваши стикеры останутся в чате.";

pub const STICKER_CLEANER_SKIP_OWN_OFF_TEXT: &str = "Ваши стикеры тоже будут удаляться.";

pub const CARDS_MENU_TEXT: &str = "<b>Карточки</b>\n\n\
Бот отправляет команду от вашего имени. Если в ответе указано, сколько ждать, бот учтёт это время. Иначе он повторит команду через заданный вами интервал. Когда выпадет карточка, сюда придёт уведомление.";

pub const CARDS_EMPTY_TEXT: &str = "Вы ещё не добавили ни одного бота.";

pub const CARDS_SETUP_CHAT_TEXT: &str = "<b>Карточки · 1 из 3</b>\n\n\
Куда отправлять команду? Пришлите имя бота с @ или ID чата. Пример: <code>@iskra_demo_cards_bot</code>.";

pub const CARDS_SETUP_COMMAND_TEXT: &str = "<b>Карточки · 2 из 3</b>\n\n\
Какую команду отправлять? Например: <code>/card</code> или <code>/getcard</code>.";

pub const CARDS_SETUP_INTERVAL_TEXT: &str = "<b>Карточки · 3 из 3</b>\n\n\
Сколько ждать, если в ответе нет времени следующей попытки? Укажите минуты или часы: <code>180</code>, <code>3ч</code>, <code>1ч 30м</code>.";

pub const CARDS_INVALID_CHAT_TEXT: &str = "Укажите имя бота с @ или числовой ID чата.";

pub const CARDS_BLOCKED_TARGET_TEXT: &str = "Этот бот в списке исключений. Выберите другого.";

pub const CARDS_INVALID_COMMAND_TEXT: &str = "Введите команду, например <code>/card</code>.";

pub const CARDS_INVALID_INTERVAL_TEXT: &str =
    "Укажите интервал в минутах или часах, например <code>180</code> или <code>1ч 30м</code>.";

pub const CARDS_SAVED_TEXT: &str = "Бот добавлен. Отправка команд включена.";

pub const CARDS_DETECTING_TEXT: &str = "Ищу команду для получения карточки…";

pub const CARDS_DETECTED_TEXT: &str = "Нашёл команду для получения карточки.";

pub const CARDS_DELETED_TEXT: &str = "Бот удалён из списка.";

pub const AUTO_RESPONDER_MENU_TEXT: &str = "<b>Автоответчик</b>\n\n\
Отвечает в новых диалогах и после долгого перерыва. Если вы писали в чат за последние 7 дней, бот не ответит за вас. Повторный автоответ возможен не раньше чем через сутки.\n\n\
К сообщению можно добавить фото, GIF и кнопки со ссылками.";

pub const AUTO_RESPONDER_NOT_CONFIGURED_TEXT: &str =
    "Нажмите «Настроить» и добавьте сообщение для автоответа.";

pub const AUTO_RESPONDER_ENABLED_TEXT: &str = "Автоответчик включён.";

pub const AUTO_RESPONDER_DISABLED_TEXT: &str = "Автоответчик выключен.";

pub const AUTO_RESPONDER_STEP1_TEXT: &str =
    "<b>Автоответчик</b>\n\nПришлите текст автоответа, фото или GIF. Можно добавить подпись.";

pub const AUTO_RESPONDER_STEP2_TEXT: &str =
    "Прикрепить фото или GIF? Пришлите файл или нажмите «Пропустить».";

pub const AUTO_RESPONDER_STEP3_TEXT: &str = "<b>Кнопки под автоответом</b>\n\n\
Пришлите по одной кнопке на строку: <code>текст - ссылка - цвет</code>. Если кнопки не нужны, нажмите «Пропустить».\n\n\
<blockquote>Сайт - https://example.org - синий</blockquote>\n\n\
Цвет можно не указывать. Доступны синий, зелёный, красный и обычный.";

pub const AUTO_RESPONDER_PREVIEW_TEXT: &str = "Так будет выглядеть автоответ. Сохранить его?";

pub const AUTO_RESPONDER_UNSUPPORTED_MEDIA_TEXT: &str = "Пришлите текст, фото или GIF.";

pub const AUTO_RESPONDER_CAPTION_TOO_LONG_TEXT: &str = "В подписи к фото или GIF может быть до 1024 символов. Нажмите «Пропустить», чтобы оставить только текст, или начните заново с более короткой подписью.";

pub const AUTO_RESPONDER_INVALID_BUTTONS_TEXT: &str =
    "Проверьте формат каждой строки: <code>текст - ссылка - цвет</code>.";

pub const AUTO_RESPONDER_SAVED_TEXT: &str = "Автоответ сохранён.";

pub const AUTO_RESPONDER_CANCELLED_TEXT: &str = "Настройка автоответчика отменена.";

pub const EMOJI_ALERT: &str = "<tg-emoji emoji-id=\"5447621159719827951\">🔔</tg-emoji>";

pub const EMOJI_CONTENT: &str = "<tg-emoji emoji-id=\"5447512780515078098\">📲</tg-emoji>";

pub const EMOJI_CARD: &str = "<tg-emoji emoji-id=\"5382205393302756700\">🖼</tg-emoji>";

pub const EMOJI_PROFILE: &str = "<tg-emoji emoji-id=\"5870994129244131212\">👤</tg-emoji>";

pub const EMOJI_DATE: &str = "<tg-emoji emoji-id=\"5445023138297447592\">🔎</tg-emoji>";

pub const CARDS_LIMIT_TEXT: &str = "Можно добавить до 20 ботов.";

pub const CARDS_DUPLICATE_TEXT: &str = "У этого бота уже есть такая команда.";
