# Установка Iskra Saver на Linux

[Обзор](../README.md) · [Настройка](#настройка) · [Tarantool](#tarantool) · [systemd](#systemd) · [Обновление](#обновление) · [Диагностика](#если-что-то-не-работает)

Понадобятся **Rust 1.95+** с Cargo, CMake, Make, компилятор C++ для [rlottie](../vendor/rlottie/) и отдельный **Tarantool 3.x**. Для видео и анимаций установите FFmpeg. Команды ниже выполняйте в Bash из корня репозитория, не из `deploy/`.

Iskra получает события через long polling. Публичный веб-сервер не нужен. Отключите webhook и не запускайте два процесса с одним токеном.

## Настройка

В [@BotFather](https://t.me/BotFather) создайте бота и включите [Secretary Mode](https://core.telegram.org/bots/features#business-bots). Добавьте бота администратором публичного канала для обязательной подписки. Иначе Telegram [не гарантирует проверку участников](https://core.telegram.org/bots/api#getchatmember).

```bash
umask 077
test -e .env || install -m 600 .env.example .env
chmod 600 .env
```

Заполните `.env` по [шаблону](../.env.example). Для первого запуска достаточно пяти обязательных полей.

<p align="center">
  <picture>
    <source media="(max-width: 700px) and (prefers-color-scheme: dark)" srcset="../docs/figures/dark/env-mobile.webp">
    <source media="(max-width: 700px)" srcset="../docs/figures/light/env-mobile.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../docs/figures/dark/env.webp">
    <img src="../docs/figures/light/env.webp" width="100%" alt="Обязательные переменные: ISKRA_BOT_TOKEN, ISKRA_ADMIN_ID, ISKRA_REQUIRED_CHANNEL_USERNAME, ISKRA_SUPPORT_URL, ISKRA_TARANTOOL_PASSWORD. Необязательные: ISKRA_MINIAPP_URL, ISKRA_ONLINER_API_ID и ISKRA_ONLINER_API_HASH.">
  </picture>
</p>

- **Администратор:** ваш числовой Telegram ID, не имя пользователя.
- **Канал:** публичное имя с `@` или без него. **Поддержка:** полная HTTPS-ссылка.
- **Mini App:** только доверенный HTTPS-адрес, например `https://app.example.org`, без подпути, параметров и `#`. Переменная управляет кнопками в меню и в ответе на `/start`. [Клиенту нужен отдельный API](../miniapp/README.md#подключение-к-telegram).
- **Онлайнер и карточки:** API ID и API hash одного приложения Telegram. Эти модули используют отдельную сессию MTProto. Для уведомлений не нужно входить в аккаунт по номеру телефона.

Все значения можно передать через окружение. Тогда файл `.env` не нужен. Значение из окружения имеет приоритет, даже если оно пустое. После изменений перезапустите бота. Не публикуйте `.env`. Если токен утёк, отзовите его в @BotFather.

## Tarantool

Для первой установки убедитесь, что `127.0.0.1:3301` свободен. При запросе введите тот же пароль, что и в `ISKRA_TARANTOOL_PASSWORD`. Процесс базы не читает `.env` бота.

```bash
umask 077
schema="$PWD/deploy/tarantool/iskra.lua"
mkdir -p data/tarantool
(
  cd data/tarantool || exit 1
  IFS= read -rsp 'Пароль Tarantool: ' ISKRA_TARANTOOL_PASSWORD || exit 1
  echo
  export ISKRA_TARANTOOL_PASSWORD
  exec tarantool "$schema"
)
```

Оставьте терминал открытым. [Скрипт](tarantool/iskra.lua) создаст схему и пользователя `iskra`. Снимки и журнал транзакций останутся в `data/tarantool/`. Не запускайте скрипт поверх общей базы.

## Первый запуск

В другом терминале из корня проекта:

```bash
umask 077
cargo build --locked --release
./target/release/iskrasaver
```

Бот ищет `.env` и `assets/` в рабочем каталоге, там же создаёт `data/`.

1. Отправьте `/start`. Если бот попросит подписаться на канал, подпишитесь и повторите команду.
2. Нажмите **Инструкция**. В Telegram откройте **Настройки → Telegram для бизнеса → Чат-боты** или **Профиль → Изменить → Автоматизация**. Путь зависит от клиента.
3. Подключите один чат с согласия собеседника. Попросите его отправить, изменить и удалить тестовую фразу. Проверьте личный чат с ботом. На собственных сообщениях этот тест не сработает.

## systemd

В [systemd/](systemd/) лежат два шаблона. Вместо `%i` systemd подставляет имя после `@`. В примере `botdemo` — вымышленное имя отдельного пользователя и группы. Замените его своим в путях и команде запуска.

1. Создайте непривилегированного пользователя и группу. В `/opt/botdemo/` разместите `iskrasaver`, `assets/` и `deploy/tarantool/iskra.lua`. Создайте рядом `data/` и разрешите службе запись только в этот подкаталог.
2. Запишите `ISKRA_TARANTOOL_PASSWORD` в `/etc/botdemo/tarantool.env`, остальные переменные — в `/etc/botdemo/telegram.env`. Формат строк: `ИМЯ=значение`. Владелец файлов — `root`, права `0600`. Служба базы получает только первый файл.
3. Установите оба файла `@.service` в `/etc/systemd/system/`. Выполните `systemctl daemon-reload`, затем `systemctl enable --now iskra-bot@botdemo.service`. Служба `iskra-tarantool@botdemo.service` запустится как зависимость. База будет в `/var/lib/botdemo-tarantool/`.

Если переносите существующую установку, сохраните её каталог базы. Не запускайте сервисы одновременно с процессами из предыдущего раздела: они используют один порт и токен.

## Обновление

Остановите бота и проверьте резервную копию. Сначала перезапустите выделенный Tarantool с актуальным [iskra.lua](tarantool/iskra.lua), затем запустите новый бинарный файл бота. Не очищайте каталог данных.

<details>
<summary><b>Разовая очистка данных старых версий</b></summary>

На копии базы без рабочего бота запустите Tarantool с `ISKRA_LEGACY_CLEANUP=preview`. Это переменная процесса базы, а не `.env` бота. Скрипт покажет число записей, которые затронет очистка. После проверки можно один раз задать `ISKRA_LEGACY_CLEANUP=apply` и убрать переменную.

Скрипт удаляет старые профили без личного чата с ботом, отметки о подписке, подключений, статистики и настроек. У карточек сбрасывает последний сохранённый ответ. Цели, команды, расписания и резервные копии остаются.

</details>

## Если что-то не работает

| Проблема | Что проверить |
| --- | --- |
| `Configuration error` | Рабочий каталог, обязательные переменные, формат URL и пару параметров MTProto |
| Нет связи с базой | Слушает ли Tarantool `127.0.0.1:3301` и совпадают ли пароли |
| Конфликт `getUpdates` | Нет ли webhook или другого процесса с тем же токеном |
| Подписка не подтверждается | Имя канала и права бота в нём |
| Нет старого текста | Пришло ли сообщение после подключения и осталось ли оно в [кеше](../PRIVACY.md#в-памяти) |
| Нет кнопки Mini App | Проверьте `ISKRA_MINIAPP_URL`, перезапустите бота и снова отправьте `/start`. Ошибки настройки меню попадают в логи |
| Mini App открывается без данных | Откройте её из Telegram. Проверьте `POST /api`, заголовок `Authorization` и ответ своего сервера |

## Интеграционные тесты

Убедитесь, что порт `43318` свободен. Из корня проекта запустите временную базу:

```bash
schema="$PWD/deploy/tarantool/iskra.lua"
cd "$(mktemp -d)" || exit 1
sed '1s/3301/43318/;2s/iskra/webtest/' "$schema" > test.lua
ISKRA_TARANTOOL_PASSWORD=webtest tarantool test.lua
```

Во втором терминале из корня проекта:

```bash
cargo test --locked -- --ignored --test-threads=1
```

После проверки остановите тестовую базу через Ctrl+C. Для [браузерных тестов](../miniapp/README.md#браузерные-тесты) нужен отдельный стенд.
