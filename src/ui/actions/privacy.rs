use super::{Action, FixedAction, callback_action};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivacyAction {
    Menu,
    Day,
    Standard,
    Clear,
    Erase,
    Confirm,
}

impl FixedAction for PrivacyAction {
    const MENU: &'static str = "public:privacy";
    const ALL: &'static [Self] = &[
        Self::Menu,
        Self::Day,
        Self::Standard,
        Self::Clear,
        Self::Erase,
        Self::Confirm,
    ];

    fn suffix(self) -> &'static str {
        match self {
            Self::Menu => "",
            Self::Day => "day",
            Self::Standard => "standard",
            Self::Clear => "clear",
            Self::Erase => "erase",
            Self::Confirm => "confirm",
        }
    }
}

impl Action for PrivacyAction {
    fn encode(&self) -> String {
        self.encode_fixed()
    }

    fn decode(data: &str) -> Option<Self> {
        Self::decode_fixed(data)
    }
}

callback_action!(PrivacyAction);
