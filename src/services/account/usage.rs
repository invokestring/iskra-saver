use crate::db::Database;
use crate::error::Result;

#[derive(Debug, Clone, Copy)]
pub struct AccountUsage {
    pub onliner: bool,
    pub enabled_card_targets: usize,
}

impl AccountUsage {
    pub fn any(self) -> bool {
        self.onliner || self.enabled_card_targets > 0
    }
}

pub async fn of(db: &Database, owner_user_id: i64) -> Result<AccountUsage> {
    let onliner = db
        .accounts
        .get(owner_user_id)
        .await?
        .is_some_and(|record| record.onliner_enabled);
    let enabled_card_targets = db.cards.enabled_count_of(owner_user_id).await?;
    Ok(AccountUsage {
        onliner,
        enabled_card_targets,
    })
}

pub async fn shared_owners(db: &Database) -> Result<Vec<i64>> {
    let mut owners: Vec<i64> = db
        .cards
        .enabled()
        .await?
        .into_iter()
        .map(|target| target.owner_user_id)
        .collect();
    let mut seen = std::collections::HashSet::new();
    owners.retain(|owner_user_id| seen.insert(*owner_user_id));
    Ok(owners)
}
