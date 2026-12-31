use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::{Mutex, MutexGuard, PoisonError};

use grammers_session::types::{
    ChannelState, DcOption, PeerId, PeerInfo, UpdateState, UpdatesState,
};
use grammers_session::{Session, SessionData};
use lru::LruCache;
use serde::{Deserialize, Serialize};

const PEER_CACHE_LIMIT: NonZeroUsize = NonZeroUsize::new(5_000).expect("non-zero peer cache");

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("stored session cannot be decoded: {0}")]
    Corrupted(String),
}

#[derive(Serialize, Deserialize)]
struct Persisted {
    home_dc: i32,
    dc_options: Vec<DcOption>,
}

struct State {
    home_dc: i32,
    dc_options: HashMap<i32, DcOption>,
    peers: LruCache<PeerId, PeerInfo>,
    updates: UpdatesState,
}

pub struct StoredSession {
    state: Mutex<State>,
}

impl StoredSession {
    fn with(home_dc: i32, dc_options: HashMap<i32, DcOption>) -> Self {
        Self {
            state: Mutex::new(State {
                home_dc,
                dc_options,
                peers: LruCache::new(PEER_CACHE_LIMIT),
                updates: UpdatesState::default(),
            }),
        }
    }

    pub fn fresh() -> Self {
        let defaults = SessionData::default();
        Self::with(defaults.home_dc, defaults.dc_options)
    }

    pub fn decode(payload: &[u8]) -> Result<Self, SessionError> {
        let persisted: Persisted = rmp_serde::from_slice(payload)
            .map_err(|error| SessionError::Corrupted(error.to_string()))?;
        let mut options = SessionData::default().dc_options;
        options.extend(
            persisted
                .dc_options
                .into_iter()
                .map(|option| (option.id, option)),
        );
        Ok(Self::with(persisted.home_dc, options))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn encode(&self) -> Result<Vec<u8>, SessionError> {
        let state = self.lock();
        let persisted = Persisted {
            home_dc: state.home_dc,
            dc_options: state
                .dc_options
                .values()
                .filter(|option| option.auth_key.is_some())
                .cloned()
                .collect(),
        };
        rmp_serde::to_vec(&persisted).map_err(|error| SessionError::Corrupted(error.to_string()))
    }
}

#[derive(Debug, thiserror::Error)]
#[error("session state is unavailable")]
pub struct SessionUnavailable;

type Pending<'a, T> = grammers_session::BoxFuture<'a, Result<T, SessionUnavailable>>;

impl Session for StoredSession {
    type Error = SessionUnavailable;

    fn home_dc_id(&self) -> Result<i32, SessionUnavailable> {
        Ok(self.lock().home_dc)
    }

    fn set_home_dc_id(&self, dc_id: i32) -> Pending<'_, ()> {
        Box::pin(async move {
            self.lock().home_dc = dc_id;
            Ok(())
        })
    }

    fn dc_option(&self, dc_id: i32) -> Result<Option<DcOption>, SessionUnavailable> {
        Ok(self.lock().dc_options.get(&dc_id).cloned())
    }

    fn set_dc_option(&self, dc_option: &DcOption) -> Pending<'_, ()> {
        let dc_option = dc_option.clone();
        Box::pin(async move {
            self.lock().dc_options.insert(dc_option.id, dc_option);
            Ok(())
        })
    }

    fn peer(&self, peer: PeerId) -> Pending<'_, Option<PeerInfo>> {
        Box::pin(async move { Ok(self.lock().peers.get(&peer).cloned()) })
    }

    fn cache_peer(&self, peer: PeerInfo) -> Pending<'_, ()> {
        Box::pin(async move {
            let mut state = self.lock();
            match state.peers.get_mut(&peer.id()) {
                Some(known) => {
                    known.extend_info(&peer);
                }
                None => {
                    state.peers.put(peer.id(), peer);
                }
            }
            Ok(())
        })
    }

    fn updates_state(&self) -> Pending<'_, UpdatesState> {
        Box::pin(async move { Ok(self.lock().updates.clone()) })
    }

    fn set_update_state(&self, update: UpdateState) -> Pending<'_, ()> {
        Box::pin(async move {
            let mut state = self.lock();
            let updates = &mut state.updates;
            match update {
                UpdateState::All(all) => *updates = all,
                UpdateState::Primary { pts, date, seq } => {
                    updates.pts = pts;
                    updates.date = date;
                    updates.seq = seq;
                }
                UpdateState::Secondary { qts } => updates.qts = qts,
                UpdateState::Channel { id, pts } => {
                    updates.channels.retain(|channel| channel.id != id);
                    updates.channels.push(ChannelState { id, pts });
                }
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_authorization_keys() {
        const AUTH_KEY_LENGTH: usize = 256;
        let session = StoredSession::fresh();
        session
            .lock()
            .dc_options
            .get_mut(&4)
            .expect("known dc")
            .auth_key = Some([7; AUTH_KEY_LENGTH]);
        session.lock().home_dc = 4;
        let restored = StoredSession::decode(&session.encode().expect("encodes")).expect("decodes");
        assert_eq!(restored.home_dc_id().expect("home dc"), 4);
        assert_eq!(
            restored
                .dc_option(4)
                .expect("option")
                .and_then(|option| option.auth_key),
            Some([7; AUTH_KEY_LENGTH])
        );
    }
}
