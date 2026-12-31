use tarant::{Client, Iter, Space, Update};

use crate::error::Result;
use crate::models::user::{BroadcastTarget, UserIdentity, UserProfile};
use crate::util::time::Timestamp;

const MAX_TELEGRAM_ID_DIGITS: usize = 18;

pub struct UserRepository {
    client: Client,
    space: Space<UserProfile>,
}

pub struct TouchedUser {
    pub previous: Option<UserProfile>,
    pub current: UserProfile,
}

impl UserRepository {
    pub(super) fn new(client: &Client) -> Self {
        Self {
            client: client.clone(),
            space: client.space("users"),
        }
    }

    pub async fn touch(
        &self,
        identity: &UserIdentity,
        private_chat_id: Option<i64>,
        subscribed: Option<bool>,
    ) -> Result<TouchedUser> {
        let username = identity.username.as_deref().map(str::to_lowercase);
        let ((previous, current),): ((Option<UserProfile>, UserProfile),) = self
            .client
            .call(
                "iskra_touch_user",
                (
                    identity.user_id,
                    username,
                    identity.first_name.as_deref(),
                    identity.last_name.as_deref(),
                    private_chat_id,
                    identity.is_premium,
                    Timestamp::now(),
                    subscribed,
                ),
            )
            .await?;
        Ok(TouchedUser { previous, current })
    }

    pub async fn get(&self, user_id: i64) -> Result<Option<UserProfile>> {
        Ok(self.space.get(user_id).await?)
    }

    pub async fn find(&self, raw_query: &str) -> Result<Option<UserProfile>> {
        let query = raw_query.trim();
        if query.is_empty() {
            return Ok(None);
        }
        let digits = query.strip_prefix('-').unwrap_or(query);
        if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) {
            if digits.len() > MAX_TELEGRAM_ID_DIGITS {
                return Ok(None);
            }
            return match query.parse() {
                Ok(user_id) => self.get(user_id).await,
                Err(_) => Ok(None),
            };
        }
        let username = query.trim_start_matches('@').to_lowercase();
        let matches = self
            .space
            .index("username")
            .select(username.as_str())
            .await?;
        Ok(matches
            .into_iter()
            .max_by_key(|profile| profile.last_seen_at))
    }

    pub async fn private_profiles(&self) -> Result<Vec<UserProfile>> {
        let mut profiles: Vec<UserProfile> = self
            .space
            .index("private_chat")
            .select(tarant::Value::Nil)
            .iterator(Iter::Gt)
            .await?
            .into_iter()
            .filter(|profile| profile.private_chat_id.is_some())
            .collect();
        profiles.sort_by_key(|profile| (profile.registered_at, profile.user_id));
        Ok(profiles)
    }

    pub async fn broadcast_targets(&self) -> Result<Vec<BroadcastTarget>> {
        Ok(self
            .private_profiles()
            .await?
            .into_iter()
            .filter(|profile| profile.bot_blocked != Some(true))
            .filter_map(|profile| {
                Some(BroadcastTarget {
                    user_id: profile.user_id,
                    chat_id: profile.private_chat_id?,
                    username: profile.username,
                })
            })
            .collect())
    }

    pub async fn set_subscribed(&self, user_id: i64, subscribed: bool) -> Result<()> {
        self.space
            .update(user_id, Update::new().set("subscribed", subscribed))
            .await?;
        Ok(())
    }

    pub async fn set_subscription_notice_at(&self, user_id: i64, moment: Timestamp) -> Result<()> {
        self.space
            .update(user_id, Update::new().set("subscription_notice_at", moment))
            .await?;
        Ok(())
    }

    pub async fn set_blocked_state(
        &self,
        user_id: i64,
        blocked: bool,
        moment: Timestamp,
    ) -> Result<bool> {
        Ok(self
            .space
            .update(user_id, blocked_state(blocked, moment))
            .await?
            .is_some())
    }

    pub async fn set_blocked_state_by_chat(
        &self,
        private_chat_id: i64,
        blocked: bool,
        moment: Timestamp,
    ) -> Result<bool> {
        let owners = self
            .space
            .index("private_chat")
            .select(private_chat_id)
            .await?;
        let mut updated = false;
        for profile in owners {
            updated |= self
                .set_blocked_state(profile.user_id, blocked, moment)
                .await?;
        }
        Ok(updated)
    }
}

fn blocked_state(blocked: bool, moment: Timestamp) -> Update {
    Update::new()
        .set("bot_blocked", blocked)
        .set("bot_blocked_at", blocked.then_some(moment))
        .set("blocked_checked_at", moment)
}
