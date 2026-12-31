<h1 align="center">
  <picture>
    <source media="(max-width: 600px)" srcset="docs/banner-mobile.webp">
    <img src="docs/banner-desktop.webp" width="100%" alt="Iskra Saver — юзербот для Telegram">
  </picture>
</h1>

<p align="center">
  <a href="#быстрый-старт"><b>Запуск</b></a> ·
  <a href="#mini-app">Mini App</a> ·
  <a href="PRIVACY.md">Приватность</a>
</p>

**Iskra Saver** — юзербот для Telegram на Rust. Когда собеседник редактирует сообщение, вы получаете в личку обе версии. Если из чата удалили текст, фото или голосовое, Iskra попробует прислать копию.

Вы сами выбираете чаты. Входящие сообщения попадают в кеш в памяти, а старую переписку Iskra не загружает. Команда `/privacy` позволяет очистить кеш или ограничить хранение 24 часами.

<details>
<summary><b>Модули и команды в Telegram</b></summary>

В личном чате с ботом откройте `/start` → **Модули**. Выдавайте только нужные [права](https://core.telegram.org/bots/api#businessbotrights).

| Модуль | Что делает | Что нужно |
| --- | --- | --- |
| Автоответчик | Отвечает в новых диалогах и после долгого перерыва. Можно добавить фото, GIF и кнопки | Право отвечать |
| Тайм-статус | Показывает местное время в имени, например `Нова [17:49]` | Право менять имя |
| Чистка стикеров | Удаляет новые стикеры. Свои можно оставить | Право удалять сообщения |
| Онлайнер | Поддерживает статус «в сети» | Сессия MTProto |
| Карточки | Отправляет команды по расписанию и учитывает время ожидания из ответа | Сессия MTProto |

**В чате с ботом:** `/start` — меню, `/help` — справка, `/privacy` — управление данными без подписки. Администратору доступен `/admin` для управления пользователями и рассылок.

**В подключённом диалоге:**

- `$mute` включает или выключает удаление новых сообщений собеседника. Это не отключение звука.
- `$zaebu` запускает счёт от 1 до 67 по кругу, редактируя сообщение. Повторный вызов останавливает счёт. До пяти запусков за 24 часа, каждый не дольше часа.
- `$stopzaebu` останавливает счёт в этом чате. Доступна также администратору.

</details>

## Mini App

В сообщении заменили «пятницу» на «субботу». Поиск в журнале найдёт его по любому из этих слов. На вкладке **Разница** видно, что именно поменялось.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screens/dark/home.webp">
    <img src="docs/screens/light/home.webp" width="31%" alt="Главная: сводка за неделю и последние события">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screens/dark/journal.webp">
    <img src="docs/screens/light/journal.webp" width="31%" alt="Журнал: поиск по чату и тексту сообщения">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screens/dark/diff.webp">
    <img src="docs/screens/light/diff.webp" width="31%" alt="Разница: бронь перенесли с пятницы на субботу, время не изменилось">
  </picture>
</p>

<details>
<summary><b>Ещё три экрана: статистика, тайм-статус и помощь</b></summary>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screens/dark/stats.webp">
    <img src="docs/screens/light/stats.webp" width="31%" alt="Статистика по дням недели и типам событий">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screens/dark/timer.webp">
    <img src="docs/screens/light/timer.webp" width="31%" alt="Выбор часового пояса, формата и позиции часов в имени">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screens/dark/help.webp">
    <img src="docs/screens/light/help.webp" width="31%" alt="Помощь по подключению и настройке модулей">
  </picture>
</p>

[Светлая тема](docs/screens/light/) · [Тёмная тема](docs/screens/dark/)

</details>

На снимках — вымышленные данные. В репозитории есть [клиент на Next.js](miniapp/README.md), **без бэкенда Mini App**. Для работы интерфейса нужен свой `POST /api`. Уведомления и модули в Telegram работают без Mini App.

## Быстрый старт

1. Создайте бота в [@BotFather](https://t.me/BotFather), включите [Secretary Mode](https://core.telegram.org/bots/features#business-bots) и добавьте бота администратором канала для подписки.
2. Скопируйте [`.env.example`](.env.example) в `.env` и заполните [пять обязательных полей](deploy/README.md#настройка).
3. [Запустите Tarantool](deploy/README.md#tarantool), затем во втором терминале из корня проекта соберите и запустите юзербота:

```bash
cargo build --locked --release
./target/release/iskrasaver
```

Отправьте `/start` и нажмите **Инструкция**. Для проверки подключите один чат с согласия собеседника и попросите его исправить тестовое сообщение.

**[Установка на Linux](deploy/README.md)** &nbsp;·&nbsp; [systemd](deploy/README.md#systemd) &nbsp;·&nbsp; [Обновление](deploy/README.md#обновление) &nbsp;·&nbsp; [Решение проблем](deploy/README.md#если-что-то-не-работает)

<details>
<summary><b>Структура проекта и тесты</b></summary>

<p align="center">
  <picture>
    <source media="(max-width: 700px) and (prefers-color-scheme: dark)" srcset="docs/figures/dark/project-mobile.webp">
    <source media="(max-width: 700px)" srcset="docs/figures/light/project-mobile.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/figures/dark/project.webp">
    <img src="docs/figures/light/project.webp" width="100%" alt="src — бот на Rust, miniapp — веб-клиент, deploy — Tarantool и systemd, assets/banner — ресурсы, vendor/rlottie — рендер стикеров">
  </picture>
</p>

Обычные тесты не требуют токена бота или запущенной базы.

```bash
cargo fmt --all -- --check
cargo test --locked
```

[Проверки клиента](miniapp/README.md#проверки) · [Интеграционные тесты](deploy/README.md#интеграционные-тесты) · [GitHub Actions](https://github.com/invokestring/iskra-saver/actions/workflows/ci.yml)

</details>

## Лицензия

[MIT с Commons Clause 1.0](LICENSE). Можно использовать юзербота, делать форки, менять код и бесплатно делиться им. Сохраняйте файл `LICENSE` целиком.

Нельзя продавать Iskra Saver, в том числе под другим названием, или брать плату за продукт или сервис, основную ценность которого даёт юзербот.

Сторонние лицензии: [rlottie](vendor/rlottie/COPYING) · [Onest](miniapp/app/fonts/OFL.txt) · [Onest Medium](assets/banner/OFL.txt) · [Lucide и Feather](miniapp/public/licenses/lucide.txt). Шаблоны карточек — [mdxcn](https://www.mdxcn.dev/).
