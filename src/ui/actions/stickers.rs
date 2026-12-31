use super::{Action, FixedAction, callback_action};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickerAction {
    Menu,
    Enable,
    Disable,
    SkipOwn,
}

impl FixedAction for StickerAction {
    const MENU: &'static str = "public:stickers";
    const ALL: &'static [Self] = &[Self::Menu, Self::Enable, Self::Disable, Self::SkipOwn];

    fn suffix(self) -> &'static str {
        match self {
            Self::Menu => "",
            Self::Enable => "enable",
            Self::Disable => "disable",
            Self::SkipOwn => "skipown",
        }
    }
}

impl Action for StickerAction {
    fn encode(&self) -> String {
        self.encode_fixed()
    }

    fn decode(data: &str) -> Option<Self> {
        Self::decode_fixed(data)
    }
}

callback_action!(StickerAction);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_fixed_actions() {
        for action in StickerAction::ALL {
            assert_eq!(StickerAction::decode(&action.encode()), Some(*action));
        }
        assert_eq!(StickerAction::SkipOwn.encode(), "public:stickers:skipown");
        assert_eq!(StickerAction::decode("public:stickersx"), None);
    }
}
