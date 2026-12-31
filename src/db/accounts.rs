use serde_bytes::ByteBuf;
use tarant::{Client, Iter, Space, Update};

use crate::error::Result;
use crate::models::account::AccountRecord;
use crate::util::time::Timestamp;

pub struct AccountRepository {
    space: Space<AccountRecord>,
}

pub struct AuthorizedAccount<'a> {
    pub session: &'a [u8],
    pub phone_mask: Option<&'a str>,
    pub account_user_id: Option<i64>,
    pub account_label: Option<&'a str>,
}

impl AccountRepository {
    pub(super) fn new(client: &Client) -> Self {
        Self {
            space: client.space("accounts"),
        }
    }

    pub async fn get(&self, owner_user_id: i64) -> Result<Option<AccountRecord>> {
        Ok(self.space.get(owner_user_id).await?)
    }

    pub async fn save_session(
        &self,
        owner_user_id: i64,
        account: AuthorizedAccount<'_>,
    ) -> Result<()> {
        let previous = self.get(owner_user_id).await?;
        let record = AccountRecord {
            owner_user_id,
            onliner_enabled: previous
                .as_ref()
                .is_some_and(|record| record.onliner_enabled),
            session: Some(ByteBuf::from(account.session.to_vec())),
            phone_mask: account.phone_mask.map(str::to_owned),
            account_user_id: account.account_user_id,
            account_label: account.account_label.map(str::to_owned),
            configured_at: previous
                .and_then(|record| record.configured_at)
                .or_else(|| Some(Timestamp::now())),
        };
        self.space.replace(&record).await?;
        Ok(())
    }

    pub async fn update_session(&self, owner_user_id: i64, session: &[u8]) -> Result<()> {
        self.space
            .update(
                owner_user_id,
                Update::new().set("session", ByteBuf::from(session.to_vec())),
            )
            .await?;
        Ok(())
    }

    pub async fn set_onliner_enabled(&self, owner_user_id: i64, enabled: bool) -> Result<()> {
        let fresh = AccountRecord {
            owner_user_id,
            onliner_enabled: enabled,
            session: None,
            phone_mask: None,
            account_user_id: None,
            account_label: None,
            configured_at: None,
        };
        self.space
            .upsert(&fresh, Update::new().set("onliner_enabled", enabled))
            .await?;
        Ok(())
    }

    pub async fn clear_session(&self, owner_user_id: i64) -> Result<()> {
        let none: Option<String> = None;
        let ops = Update::new()
            .set("onliner_enabled", false)
            .set("session", none.clone())
            .set("phone_mask", none.clone())
            .set("account_user_id", none.clone())
            .set("account_label", none);
        self.space.update(owner_user_id, ops).await?;
        Ok(())
    }

    pub async fn onliner_owner_ids(&self) -> Result<Vec<i64>> {
        Ok(self
            .space
            .select(())
            .iterator(Iter::All)
            .await?
            .into_iter()
            .filter(|record| record.onliner_enabled && record.is_authorized())
            .map(|record| record.owner_user_id)
            .collect())
    }
}
