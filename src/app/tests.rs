mod privacy;

use super::*;
use crate::{config, db::Database};
use axum::{Json, Router, extract::Path, routing::post};
use paperplane::types::{BusinessMessagesDeleted, Message};
use serde_json::{Value, json};
use tokio::{net::TcpListener, sync::mpsc};

pub(super) const TOKEN: &str = concat!("123456789:", "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");

#[test]
fn start_opens_web_app_only_when_configured() {
    use crate::ui::keyboards::start::home;
    config::init_for_tests();
    let url = "https://test.invalid/";
    let keyboard = home(Some(url)).inline_keyboard;
    assert_eq!(keyboard[0][0].web_app.as_ref().unwrap().url, url);
    assert_eq!(json!(&keyboard[1..]), json!(home(None).inline_keyboard));
}

pub(crate) async fn test_app(telegram: Router) -> (App, tokio::task::JoinHandle<()>) {
    config::init_for_tests();
    let options = tarant::ConnectOptions::new("127.0.0.1:43318")
        .user("webtest")
        .password("webtest");
    let db = Arc::new(Database::over(
        tarant::Client::with_options(options).await.unwrap(),
    ));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let bot = paperplane::Bot::builder(paperplane::Token::parse(TOKEN).unwrap())
        .api_url(format!("http://{}", listener.local_addr().unwrap()))
        .build();
    let telegram = telegram.route(
        "/{token}/getChatMember",
        post(|Json(request): Json<Value>| async move {
            Json(json!({"ok":true,"result":{"status":"member","user":{
                "id": request["user_id"], "is_bot":false, "first_name":"Test"
            }}}))
        }),
    );
    let server = tokio::spawn(async move { axum::serve(listener, telegram).await.unwrap() });
    let paths = config::Paths::under(std::path::Path::new("target/bot-test"));
    let core = Core::assemble(bot, db, paths, "test_bot".into())
        .await
        .unwrap();
    let features = Features::assemble(&core);
    (App::new(Arc::new(core), Arc::new(features)), server)
}

#[test]
#[ignore = "requires isolated Tarantool on 127.0.0.1:43318 with test credentials"]
fn author_notifications() {
    crate::build_runtime().unwrap().block_on(async {
        tokio::spawn(check_notifications()).await.unwrap();
    });
}

async fn check_notifications() {
    let (send, mut received) = mpsc::channel(24);
    let telegram = Router::new().route(
        "/{token}/{method}",
        post(move |Path((_, method)): Path<(String,String)>, Json(body): Json<Value>| async move {
            let chat = body["chat_id"].clone();
            let restricted = body["reply_markup"]["inline_keyboard"][0][0]["url"] == "tg://user?id=456";
            send.try_send((method,body)).unwrap();
            if restricted {
                return Json(json!({"ok":false,"error_code":400,"description":"Bad Request: BUTTON_USER_PRIVACY_RESTRICTED"}));
            }
            Json(json!({"ok":true,"result":{"message_id":50,"date":123,"chat":{"type":"private","id":chat}}}))
        }),
    );
    let (app, server) = Box::pin(test_app(telegram)).await;
    let owner = rand::random_range(6000000..7000000i64);
    let connection = format!("logger-{owner}");
    let record = serde_json::from_value(json!({
        "id":connection,"user_chat_id":owner,"date":123,"is_enabled":true,
        "user":{"id":owner,"is_bot":false,"first_name":"Owner"},"rights":{"can_reply":true}
    }))
    .unwrap();
    app.core.connections.register(&record).await.unwrap();
    let inbox = &app.features.inbox;
    let message = |id: i64, sender: i64, content: Value| {
        let mut data = json!({"business_connection_id":connection,"message_id":id,"date":123,
            "chat":{"id":sender,"type":"private"},
            "from":{"id":sender,"is_bot":false,"first_name":"Lumi"}
        });
        data.as_object_mut()
            .unwrap()
            .extend(content.as_object().unwrap().clone());
        serde_json::from_value::<Message>(data).unwrap()
    };
    let deleted = |ids: &[i64]| {
        serde_json::from_value::<BusinessMessagesDeleted>(json!({
            "business_connection_id":connection,"chat":{"id":123,"type":"private"},"message_ids":ids
        }))
        .unwrap()
    };
    let expect_button = |method: &str, (actual, body): (String, Value), url: &str| {
        assert_eq!(actual, method);
        assert_eq!(body["chat_id"], owner);
        assert_eq!(
            body["reply_markup"],
            json!({"inline_keyboard":[[{
                "text":"Кто писал?","url":url,"icon_custom_emoji_id":"5447181973544008180"
            }]]})
        );
    };
    let gift = message(
        1,
        123,
        json!({"gift":{"gift":{"id":"a","star_count":10,"sticker":{
            "file_id":"f","file_unique_id":"u","type":"regular","width":64,"height":64,
            "is_animated":false,"is_video":false
        }}}}),
    );
    Box::pin(inbox.handle_new(&gift)).await.unwrap();
    Box::pin(inbox.handle_edited(&gift)).await.unwrap();
    Box::pin(inbox.handle_deleted(&deleted(&[1])))
        .await
        .unwrap();
    assert!(received.try_recv().is_err());
    let original = message(2, 123, json!({"text":"original version"}));
    Box::pin(inbox.handle_new(&original)).await.unwrap();
    assert!(app.core.db.users.get(123).await.unwrap().is_none());
    assert!(received.try_recv().is_err());
    let mut edit = message(2, 123, json!({"text":"edited","edit_date":124}));
    edit.from.as_mut().unwrap().username = Some("iskra_demo_lumi".into());
    Box::pin(inbox.handle_edited(&edit)).await.unwrap();
    let profile = "https://t.me/iskra_demo_lumi?profile";
    let edited = received.try_recv().unwrap();
    let text = edited.1["text"].as_str().unwrap();
    assert!(text.contains("original version") && text.contains("edited"));
    expect_button("sendMessage", edited, profile);
    assert!(app.core.db.users.get(123).await.unwrap().is_none());
    assert!(
        app.core
            .db
            .users
            .find("@iskra_demo_lumi")
            .await
            .unwrap()
            .is_none()
    );
    Box::pin(inbox.handle_deleted(&deleted(&[2])))
        .await
        .unwrap();
    expect_button("sendMessage", received.try_recv().unwrap(), profile);
    let media = message(
        3,
        123,
        json!({"voice":{"file_id":"voice","file_unique_id":"v","duration":5},"edit_date":125}),
    );
    Box::pin(inbox.handle_edited(&media)).await.unwrap();
    let link = "tg://user?id=123";
    expect_button("sendVoice", received.try_recv().unwrap(), link);
    Box::pin(inbox.handle_new(&message(4, 123, json!({"text":"hello"}))))
        .await
        .unwrap();
    Box::pin(inbox.handle_deleted(&deleted(&[3, 4])))
        .await
        .unwrap();
    expect_button("sendRichMessage", received.try_recv().unwrap(), link);
    expect_button("sendVoice", received.try_recv().unwrap(), link);
    Box::pin(inbox.handle_edited(&message(5, 456, json!({"text":"private","edit_date":126}))))
        .await
        .unwrap();
    expect_button(
        "sendMessage",
        received.try_recv().unwrap(),
        "tg://user?id=456",
    );
    let (method, fallback) = received.try_recv().unwrap();
    assert_eq!(method, "sendMessage");
    assert!(fallback.get("reply_markup").is_none());
    assert!(received.try_recv().is_err());
    let mut pending = message(6, 123, json!({"text":"removed after ban"}));
    let handle = format!("demo_peer_{owner}");
    pending.from.as_mut().unwrap().username = Some(handle.clone());
    Box::pin(inbox.handle_new(&pending)).await.unwrap();
    app.core
        .db
        .bans
        .create(None, Some(&handle), None, None)
        .await
        .unwrap();
    app.core.access.forget_ban_misses();
    Box::pin(inbox.handle_deleted(&deleted(&[6])))
        .await
        .unwrap();
    assert!(received.try_recv().is_err());
    assert!(
        app.core
            .db
            .bans
            .resolve_active(Some(123), None)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        app.features
            .bans
            .unban(&format!("@{handle}"))
            .await
            .unwrap()
    );
    assert!(
        app.core
            .db
            .bans
            .resolve_active(Some(123), None)
            .await
            .unwrap()
            .is_none()
    );

    let mut changed = message(7, 123, json!({"text":"renamed"}));
    Box::pin(inbox.handle_new(&changed)).await.unwrap();
    app.core
        .db
        .bans
        .create(None, Some(&handle), None, None)
        .await
        .unwrap();
    changed.from.as_mut().unwrap().username = Some(handle.clone());
    changed.message_id = 8;
    Box::pin(inbox.handle_new(&changed)).await.unwrap();
    assert!(
        app.core
            .messages
            .take_deleted(
                &crate::state::snapshot::ChatKey::new(&connection, 123),
                &[8]
            )
            .snapshots
            .is_empty()
    );
    assert!(
        app.features
            .bans
            .unban(&format!("@{handle}"))
            .await
            .unwrap()
    );
    assert!(!app.erase_owner(owner).await.unwrap());
    assert!(!app.core.db.maintenance.erase_owner(owner).await.unwrap());
    app.core
        .db
        .connections
        .set_muted(&connection, 123, true)
        .await
        .unwrap();
    app.features
        .responder
        .note_owner_activity(owner, &connection, 123, crate::util::time::Timestamp::now())
        .await
        .unwrap();
    assert!(
        app.core
            .db
            .auto_responder
            .chat_state(owner, &connection, 123)
            .await
            .unwrap()
            .is_some()
    );
    app.core.business.unregister(&connection).await.unwrap();
    assert!(
        !app.core
            .db
            .connections
            .is_muted(&connection, 123)
            .await
            .unwrap()
    );
    assert!(
        app.core
            .db
            .auto_responder
            .chat_state(owner, &connection, 123)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        app.core
            .messages
            .take_deleted(
                &crate::state::snapshot::ChatKey::new(&connection, 123),
                &[7]
            )
            .snapshots
            .is_empty()
    );
    assert!(app.erase_owner(owner).await.unwrap());
    app.shutdown().await;
    app.core.db.close().await;
    server.abort();
}
