use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use axum::{Json, Router, extract::Path, routing::post};
use paperplane::{Bot, Dispatcher, FsmExtension, MemoryStorage};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::app::App;
use crate::models::auto_responder::ResponderContent;
use crate::util::time::Timestamp;

struct Dialog {
    dispatcher: Dispatcher,
    bot: Bot,
    owner: i64,
    sequence: i64,
    messages: mpsc::UnboundedReceiver<(i64, Value)>,
}

impl Dialog {
    async fn feed(&mut self, mut update: Value) {
        self.sequence += 1;
        update["update_id"] = json!(self.sequence);
        let update = serde_json::from_value(update).unwrap();
        self.dispatcher
            .feed(self.bot.clone(), update)
            .await
            .unwrap();
    }

    async fn press(&mut self, actor: i64, message_id: i64, action: &str) {
        self.feed(json!({"callback_query":{
            "id":self.sequence.to_string(), "chat_instance":"demo", "data":action,
            "from":{"id":actor,"first_name":"Lumi","is_bot":false},
            "message":{"message_id":message_id,"date":Timestamp::now().unix(),
                "chat":{"id":self.owner,"type":"private"},
                "from":{"id":123456789,"first_name":"Test","is_bot":true},"text":"Menu"}
        }}))
        .await;
    }

    fn take(&mut self, expected: &str) -> i64 {
        let (id, body) = self
            .messages
            .try_recv()
            .expect("response in the private chat");
        assert_eq!(body["chat_id"], self.owner);
        let text = body["text"].as_str().unwrap();
        assert!(text.contains(expected), "{text}");
        id
    }
}

async fn setup(owner: i64) -> (App, Dialog, tokio::task::JoinHandle<()>) {
    let (send, messages) = mpsc::unbounded_channel();
    let sequence = Arc::new(AtomicI64::new(100));
    let telegram = Router::new()
        .route("/{token}/getMe", post(|| async {
            Json(json!({"ok":true,"result":{"id":123456789,"is_bot":true,"first_name":"Test","username":"test_bot"}}))
        }))
        .route("/{token}/{method}", post(move |Path((_, method)): Path<(String,String)>, Json(body): Json<Value>| {
            let send = send.clone();
            let id = sequence.fetch_add(1, Ordering::Relaxed);
            async move {
                if method == "sendMessage" {
                    let chat = body["chat_id"].clone();
                    send.send((id,body)).unwrap();
                    Json(json!({"ok":true,"result":{"message_id":id,"date":123,"chat":{"type":"private","id":chat}}}))
                } else {
                    Json(json!({"ok":true,"result":true}))
                }
            }
        }));
    let (app, server) = Box::pin(super::test_app(telegram)).await;
    let dispatcher = Dispatcher::new(crate::handlers::router())
        .data(app.clone())
        .extension(FsmExtension::new(MemoryStorage::new()));
    let dialog = Dialog {
        dispatcher,
        bot: app.core.bot.clone(),
        owner,
        sequence: 0,
        messages,
    };
    (app, dialog, server)
}

#[test]
#[ignore = "requires isolated Tarantool on 127.0.0.1:43318 with test credentials"]
fn privacy_controls() {
    crate::build_runtime().unwrap().block_on(async {
        tokio::spawn(check_privacy()).await.unwrap();
    });
}

async fn check_privacy() {
    let owner = rand::random_range(7000000..8000000i64);
    let other = owner + 1000000;
    let (app, mut dialog, server) = setup(owner).await;
    let db = &app.core.db;
    let user = json!({"id":owner,"first_name":"Lumi","is_bot":false});
    let profile = serde_json::from_value(user.clone()).unwrap();
    dialog
        .feed(
            json!({"message":{"message_id":1,"date":123,"chat":{"id":owner,"type":"private"},
        "from": user,"text":"/privacy","entities":[{"type":"bot_command","offset":0,"length":8}]}}),
        )
        .await;
    let page = dialog.take("без ограничения по времени");
    assert!(db.users.get(owner).await.unwrap().is_none());
    assert!(db.commands.stats(owner).await.unwrap().is_empty());
    app.core
        .profiles
        .register_private(&profile, owner)
        .await
        .unwrap();
    app.core
        .profiles
        .record_command(owner, "/start")
        .await
        .unwrap();
    app.features
        .responder
        .save(
            owner,
            &ResponderContent {
                text: Some("template".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    db.sticker_cleaner.set_enabled(owner, true).await.unwrap();
    db.sticker_cleaner.set_enabled(other, true).await.unwrap();
    db.accounts.set_onliner_enabled(owner, false).await.unwrap();
    db.timers
        .save_choice(
            owner,
            crate::db::TimerChoice {
                timezone_id: "UTC",
                timezone_label: None,
                format_key: "square",
                position_key: "end",
            },
        )
        .await
        .unwrap();
    db.owner_blocks.mark_blocked(owner, other).await.unwrap();
    db.commands
        .add_invocation(owner, "$zaebu", Timestamp::now())
        .await
        .unwrap();
    db.bans.create(Some(owner), None, None, None).await.unwrap();
    let at = Timestamp::now();
    app.core.messages.set_card_reply(owner, 1, at, "own".into());
    app.core
        .messages
        .set_card_reply(other, 1, at, "other".into());

    dialog.press(owner, page, "public:privacy:day").await;
    let prompt = dialog.take("Ограничить кеш 24 часами");
    assert!(!app.core.messages.short_retention(owner));
    dialog.press(owner, prompt, "public:privacy:confirm").await;
    let page = dialog.take("до 24 часов с момента получения каждой версии");
    assert!(
        db.maintenance
            .short_retention_owners()
            .await
            .unwrap()
            .contains(&owner)
    );
    dialog.press(owner, page, "public:privacy:clear").await;
    let prompt = dialog.take("Очистить кеш");
    dialog.press(other, prompt, "public:privacy:confirm").await;
    dialog.press(owner, page, "public:privacy:confirm").await;
    assert_eq!(
        app.core.messages.card_reply(owner, 1, at).as_deref(),
        Some("own")
    );
    dialog.press(owner, prompt, "public:privacy:confirm").await;
    let page = dialog.take("Ваш кеш очищен");
    assert!(app.core.messages.card_reply(owner, 1, at).is_none());
    assert_eq!(
        app.core.messages.card_reply(other, 1, at).as_deref(),
        Some("other")
    );
    assert!(app.core.messages.short_retention(owner));
    assert!(db.auto_responder.get(owner).await.unwrap().is_some());

    dialog.press(owner, page, "public:privacy:erase").await;
    let cancelled = dialog.take("Удалить профиль");
    dialog.press(owner, cancelled, "public:privacy").await;
    let page = dialog.take("до 24 часов с момента получения каждой версии");
    dialog
        .press(owner, cancelled, "public:privacy:confirm")
        .await;
    assert!(db.users.get(owner).await.unwrap().is_some());
    dialog.press(owner, page, "public:privacy:erase").await;
    let prompt = dialog.take("Удалить профиль");
    dialog.press(owner, prompt, "public:privacy:confirm").await;
    dialog.take("Ваш профиль и настройки удалены");
    assert!(db.users.get(owner).await.unwrap().is_none());
    assert!(db.accounts.get(owner).await.unwrap().is_none());
    assert!(db.timers.get(owner).await.unwrap().is_none());
    assert!(
        !db.owner_blocks
            .is_blocked_by_owner(owner, other)
            .await
            .unwrap()
    );
    assert_eq!(
        db.commands
            .count_recent_invocations(owner, "$zaebu", Timestamp::from_unix(0))
            .await
            .unwrap(),
        1
    );
    assert!(db.commands.stats(owner).await.unwrap().is_empty());
    assert!(db.auto_responder.get(owner).await.unwrap().is_none());
    assert!(db.sticker_cleaner.get(owner).await.unwrap().is_none());
    assert!(db.sticker_cleaner.get(other).await.unwrap().is_some());
    assert!(
        !db.maintenance
            .short_retention_owners()
            .await
            .unwrap()
            .contains(&owner)
    );
    assert!(
        db.bans
            .resolve_active(Some(owner), None)
            .await
            .unwrap()
            .is_some()
    );
    app.core
        .profiles
        .register_private(&profile, owner)
        .await
        .unwrap();
    dialog.press(owner, prompt, "public:privacy:confirm").await;
    assert!(db.users.get(owner).await.unwrap().is_some());
    db.bans.lift(Some(owner), None).await.unwrap();
    assert!(app.erase_owner(owner).await.unwrap());
    assert!(app.erase_owner(other).await.unwrap());
    app.shutdown().await;
    db.close().await;
    server.abort();
}
