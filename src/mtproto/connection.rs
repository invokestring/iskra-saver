use std::sync::Arc;

use grammers_client::sender::{ConnectionParams, NoRetries, SenderPoolHandle};
use grammers_client::session::updates::UpdatesLike;
use grammers_client::{Client, SenderPool};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::errors::AccountError;
use super::session::StoredSession;
use crate::config::{
    self, ONLINER_APP_VERSION, ONLINER_DEVICE_MODEL, ONLINER_LANG_CODE, ONLINER_SYSTEM_LANG_CODE,
    ONLINER_SYSTEM_VERSION,
};

#[derive(Clone, Copy)]
pub struct Credentials {
    pub api_id: i32,
    pub api_hash: &'static str,
}

pub fn credentials() -> Result<Credentials, AccountError> {
    let (api_id, api_hash) = config::get()
        .onliner
        .as_ref()
        .ok_or(AccountError::NotConfigured)?;
    Ok(Credentials {
        api_id: *api_id,
        api_hash,
    })
}

fn connection_params() -> ConnectionParams {
    ConnectionParams {
        device_model: ONLINER_DEVICE_MODEL.to_owned(),
        system_version: ONLINER_SYSTEM_VERSION.to_owned(),
        app_version: ONLINER_APP_VERSION.to_owned(),
        system_lang_code: ONLINER_SYSTEM_LANG_CODE.to_owned(),
        lang_code: ONLINER_LANG_CODE.to_owned(),
        retry_policy: Box::new(NoRetries),
        ..ConnectionParams::default()
    }
}

pub struct Connection {
    pub client: Client,
    pub session: Arc<StoredSession>,
    pool: SenderPoolHandle,
    runner: JoinHandle<()>,
}

impl Connection {
    pub fn open(
        session: Arc<StoredSession>,
        credentials: Credentials,
    ) -> (Self, mpsc::Receiver<UpdatesLike>) {
        let pool = SenderPool::with_configuration(
            Arc::clone(&session),
            credentials.api_id,
            connection_params(),
        );
        let client = Client::new(pool.handle.clone());
        let runner = tokio::spawn(pool.runner.run());
        let connection = Self {
            client,
            session,
            pool: pool.handle.thin,
            runner,
        };
        (connection, pool.updates)
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.pool.quit();
        self.runner.abort();
    }
}
