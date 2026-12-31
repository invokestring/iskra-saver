use grammers_client::Client;
use grammers_client::peer::Peer;
use grammers_client::session::Session;
use grammers_client::session::types::{PeerId, PeerRef};

use super::connection::Connection;
use super::errors::AccountError;
use super::identity::display_name;
use super::session::StoredSession;

const DIALOG_SCAN_LIMIT: usize = 500;

#[derive(Debug, Clone)]
pub struct ChatTarget {
    pub peer: PeerRef,
    pub chat_id: i64,
    pub title: Option<String>,
    pub is_user: bool,
}

fn unresolved(reference: &str) -> AccountError {
    AccountError::Request(format!(
        "could not resolve chat {}",
        crate::util::text::log_clean(Some(reference))
    ))
}

async fn target_of(peer: &Peer, reference: &str) -> Result<ChatTarget, AccountError> {
    let peer_ref = peer
        .to_ref()
        .await
        .ok()
        .flatten()
        .ok_or_else(|| unresolved(reference))?;
    let title = match peer {
        Peer::User(user) => Some(display_name(user)),
        other => other.name().map(str::to_owned),
    };
    Ok(ChatTarget {
        peer: peer_ref,
        chat_id: peer.id().bot_api_dialog_id_unchecked(),
        title,
        is_user: matches!(peer, Peer::User(_)),
    })
}

async fn by_username(
    client: &Client,
    username: &str,
    reference: &str,
) -> Result<Peer, AccountError> {
    client
        .resolve_username(username)
        .await
        .ok()
        .flatten()
        .ok_or_else(|| unresolved(reference))
}

pub async fn cached_ref(session: &StoredSession, id: PeerId) -> Option<PeerRef> {
    let auth = session.peer(id).await.ok().flatten()?.auth()?;
    Some(PeerRef { id, auth })
}

async fn cached_peer(connection: &Connection, id: PeerId) -> Option<Peer> {
    let peer_ref = cached_ref(&connection.session, id).await?;
    connection.client.resolve_peer(peer_ref).await.ok()
}

async fn scanned_peer(client: &Client, id: PeerId) -> Option<Peer> {
    let mut dialogs = client.iter_dialogs();
    for _ in 0..DIALOG_SCAN_LIMIT {
        let dialog = dialogs.next().await.ok().flatten()?;
        if dialog.peer().id() == id {
            return Some(dialog.peer().clone());
        }
    }
    None
}

async fn by_numeric_id(
    connection: &Connection,
    chat_id: i64,
    reference: &str,
) -> Result<Peer, AccountError> {
    let id = PeerId::from_bot_api_dialog_id(chat_id).ok_or_else(|| unresolved(reference))?;
    match cached_peer(connection, id).await {
        Some(peer) => Ok(peer),
        None => scanned_peer(&connection.client, id)
            .await
            .ok_or_else(|| unresolved(reference)),
    }
}

pub async fn resolve(connection: &Connection, reference: &str) -> Result<ChatTarget, AccountError> {
    let client = &connection.client;
    let trimmed = reference.trim();
    let peer = match trimmed.strip_prefix('@') {
        Some(username) => by_username(client, username, reference).await?,
        None => match trimmed.parse::<i64>() {
            Ok(chat_id) => by_numeric_id(connection, chat_id, reference).await?,
            Err(_) => by_username(client, trimmed, reference).await?,
        },
    };
    target_of(&peer, reference).await
}
