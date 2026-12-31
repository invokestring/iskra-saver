use super::App;
use crate::error::Result;

impl App {
    pub(crate) async fn set_short_retention(&self, owner: i64, enabled: bool) -> Result<()> {
        self.core
            .db
            .maintenance
            .set_short_retention(owner, enabled)
            .await?;
        self.core.messages.set_short_retention(owner, enabled);
        Ok(())
    }

    pub(crate) async fn erase_owner(&self, owner: i64) -> Result<bool> {
        let core = &self.core;
        if core.connections.has_saved_connection(owner) || !core.profiles.erase_owner(owner).await?
        {
            return Ok(false);
        }
        self.features.account.forget_user(owner).await;
        self.features.timer.deactivate(owner);
        self.features.cleaner.forget_user(owner);
        self.features.responder.forget_user(owner);
        self.features.welcome.forget_user(owner);
        core.access.forget_user(owner);
        core.zones.forget_user(owner);
        core.messages.clear_owner(owner);
        core.messages.set_short_retention(owner, false);
        Ok(true)
    }
}
