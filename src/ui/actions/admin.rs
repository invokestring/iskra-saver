use paperplane::types::InlineKeyboardButtonStyle;

use super::{Action, callback_action, tail};

const PREFIX: &str = "admin:";
const BAN_DURATION_PREFIX: &str = "admin:ban_duration:";
const STYLE_PREFIX: &str = "admin:bc:style:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BanTerm {
    Forever,
    Days(u8),
}

impl BanTerm {
    pub const CHOICES: [Self; 4] = [Self::Forever, Self::Days(1), Self::Days(7), Self::Days(30)];

    fn key(self) -> String {
        match self {
            Self::Forever => "forever".to_owned(),
            Self::Days(count) => count.to_string(),
        }
    }

    fn parse(key: &str) -> Option<Self> {
        Self::CHOICES.into_iter().find(|term| term.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Forever => "Навсегда",
            Self::Days(1) => "1 день",
            Self::Days(7) => "7 дней",
            Self::Days(_) => "30 дней",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BroadcastStyle {
    Plain,
    Primary,
    Success,
    Danger,
}

impl BroadcastStyle {
    const ALL: [Self; 4] = [Self::Plain, Self::Primary, Self::Success, Self::Danger];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Plain => "none",
            Self::Primary => "primary",
            Self::Success => "success",
            Self::Danger => "danger",
        }
    }

    pub fn button_style(self) -> Option<InlineKeyboardButtonStyle> {
        match self {
            Self::Plain => None,
            Self::Primary => Some(InlineKeyboardButtonStyle::Primary),
            Self::Success => Some(InlineKeyboardButtonStyle::Success),
            Self::Danger => Some(InlineKeyboardButtonStyle::Danger),
        }
    }

    pub fn stored_key(self) -> Option<&'static str> {
        self.button_style().map(|_| self.key())
    }

    pub fn from_stored(key: &str) -> Option<Self> {
        Self::parse(key).filter(|style| style.button_style().is_some())
    }

    fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|style| style.key() == key)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminAction {
    Panel,
    Back,
    Ban,
    Unban,
    Search,
    Shutdown,
    ShutdownCancel,
    ShutdownEnable,
    Broadcast,
    BanDuration(BanTerm),
    BroadcastAddButton,
    BroadcastSkipButton,
    BroadcastSkipMedia,
    BroadcastStyle(BroadcastStyle),
    BroadcastConfirm,
    BroadcastCancel,
    Expired,
}

impl AdminAction {
    const FIXED: [Self; 14] = [
        Self::Panel,
        Self::Back,
        Self::Ban,
        Self::Unban,
        Self::Search,
        Self::Shutdown,
        Self::ShutdownCancel,
        Self::ShutdownEnable,
        Self::Broadcast,
        Self::BroadcastAddButton,
        Self::BroadcastSkipButton,
        Self::BroadcastSkipMedia,
        Self::BroadcastConfirm,
        Self::BroadcastCancel,
    ];
}

impl Action for AdminAction {
    fn encode(&self) -> String {
        let key = match self {
            Self::Panel => "panel",
            Self::Back => "back",
            Self::Ban => "ban",
            Self::Unban => "unban",
            Self::Search => "search",
            Self::Shutdown => "shutdown",
            Self::ShutdownCancel => "shutdown_cancel",
            Self::ShutdownEnable => "shutdown_enable",
            Self::Broadcast => "broadcast",
            Self::BroadcastAddButton => "bc:add_button",
            Self::BroadcastSkipButton => "bc:skip_button",
            Self::BroadcastSkipMedia => "bc:skip_media",
            Self::BroadcastConfirm => "bc:confirm",
            Self::BroadcastCancel => "bc:cancel",
            Self::Expired => "expired",
            Self::BanDuration(term) => return format!("{BAN_DURATION_PREFIX}{}", term.key()),
            Self::BroadcastStyle(style) => return format!("{STYLE_PREFIX}{}", style.key()),
        };
        format!("{PREFIX}{key}")
    }

    fn decode(data: &str) -> Option<Self> {
        if let Some(key) = tail(data, BAN_DURATION_PREFIX) {
            return Some(BanTerm::parse(key).map_or(Self::Expired, Self::BanDuration));
        }
        if let Some(key) = tail(data, STYLE_PREFIX) {
            return Some(BroadcastStyle::parse(key).map_or(Self::Expired, Self::BroadcastStyle));
        }
        tail(data, PREFIX)?;
        Some(
            Self::FIXED
                .into_iter()
                .find(|action| action.encode() == data)
                .unwrap_or(Self::Expired),
        )
    }
}

callback_action!(AdminAction);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_actions() {
        let parametric = [
            AdminAction::BanDuration(BanTerm::Forever),
            AdminAction::BanDuration(BanTerm::Days(7)),
            AdminAction::BroadcastStyle(BroadcastStyle::Plain),
            AdminAction::BroadcastStyle(BroadcastStyle::Danger),
        ];
        for action in AdminAction::FIXED.into_iter().chain(parametric) {
            assert_eq!(AdminAction::decode(&action.encode()), Some(action));
        }
        assert_eq!(
            AdminAction::BanDuration(BanTerm::Days(30)).encode(),
            "admin:ban_duration:30"
        );
        assert_eq!(
            AdminAction::decode("admin:unknown"),
            Some(AdminAction::Expired)
        );
        assert_eq!(AdminAction::decode("public:features"), None);
    }
}
