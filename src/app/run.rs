use std::sync::Arc;

use paperplane::types::{BotCommand, MenuButton, MenuButtonDefault, MenuButtonWebApp, WebAppInfo};
use paperplane::{Bot, Dispatcher, FsmExtension, MemoryStorage};

use super::{App, Core, Features};
use crate::config::{HANDLER_DRAIN_TIMEOUT, Paths, UPDATE_CONCURRENCY};
use crate::console;
use crate::db::Database;
use crate::error::Result;
use crate::handlers;
use crate::telegram;

const BOT_COMMANDS: [(&str, &str); 4] = [
    ("start", "Подключение бота"),
    ("help", "Подсказки по командам"),
    ("privacy", "Хранение и удаление моих данных"),
    ("admin", "Панель администратора"),
];

pub async fn serve(paths: Paths) -> Result<()> {
    for directory in [&paths.data_dir, &paths.assets_dir, &paths.logs_dir] {
        tokio::fs::create_dir_all(directory).await?;
    }
    let bot = telegram::bot::build(&crate::config::get().bot_token)?;
    let db = Arc::new(Database::connect().await?);
    let users_count = db.maintenance.private_users().await?;
    println!(
        "{}",
        console::startup_banner(usize::try_from(users_count).unwrap_or(usize::MAX))
    );
    let outcome = serve_with(bot, Arc::clone(&db), paths).await;
    db.close().await;
    outcome
}

async fn serve_with(bot: Bot, db: Arc<Database>, paths: Paths) -> Result<()> {
    let config = crate::config::get();
    let me = bot.get_me().await?;
    let username = me
        .username
        .ok_or_else(|| crate::error::Error::invalid("missing bot username"))?;
    tracing::info!("Logged in as @{username} (id={})", me.id);
    let core = Core::assemble(bot.clone(), db, paths, username).await?;
    let features = Features::assemble(&core);
    let app = App::new(Arc::new(core), Arc::new(features));
    configure_bot(&bot, config.miniapp_url.clone()).await?;
    app.start_background();
    let dispatcher = Dispatcher::new(handlers::router())
        .data(app.clone())
        .extension(FsmExtension::new(MemoryStorage::new()))
        .concurrency(paperplane::Concurrency::per_chat(UPDATE_CONCURRENCY))
        .shutdown_timeout(HANDLER_DRAIN_TIMEOUT);
    tracing::info!("Using direct polling");
    let polled = dispatcher.run_polling(bot).await;
    app.shutdown().await;
    polled.map_err(|error| crate::error::Error::invalid(format!("polling stopped: {error}")))
}

async fn configure_bot(bot: &Bot, url: Option<String>) -> Result<()> {
    let commands = BOT_COMMANDS.map(|(command, description)| BotCommand::new(command, description));
    bot.set_my_commands(commands).await?;
    let menu = match url {
        Some(url) => MenuButton::from(MenuButtonWebApp::new("Открыть", WebAppInfo::new(url))),
        None => MenuButton::from(MenuButtonDefault::new()),
    };
    if let Err(error) = bot.set_chat_menu_button().menu_button(menu).await {
        tracing::warn!("Menu button was not configured: {error}");
    }
    Ok(())
}

#[cfg(test)]
#[tokio::test]
async fn telegram_menu_follows_the_configured_web_app() {
    use axum::{Json, Router, routing::post};
    use serde_json::{Value, json};
    use tokio::{net::TcpListener, sync::mpsc};

    let (send, mut received) = mpsc::channel(2);
    let telegram = Router::new()
        .route(
            "/{token}/setMyCommands",
            post(|| async { Json(json!({"ok":true,"result":true})) }),
        )
        .route(
            "/{token}/setChatMenuButton",
            post(move |Json(body): Json<Value>| async move {
                send.send(body["menu_button"].clone()).await.unwrap();
                Json(json!({"ok":true,"result":true}))
            }),
        );
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let token = paperplane::Token::parse(super::tests::TOKEN).unwrap();
    let bot = Bot::builder(token)
        .api_url(format!("http://{}", socket.local_addr().unwrap()))
        .build();
    let server = tokio::spawn(async move { axum::serve(socket, telegram).await.unwrap() });
    let url = "https://test.invalid/";
    configure_bot(&bot, Some(url.into())).await.unwrap();
    let menu = received.try_recv().unwrap();
    assert_eq!(menu["type"], "web_app");
    assert_eq!(menu["web_app"]["url"], url);
    configure_bot(&bot, None).await.unwrap();
    assert_eq!(received.try_recv().unwrap()["type"], "default");
    server.abort();
}
