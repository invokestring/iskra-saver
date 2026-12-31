use super::{Action, FixedAction, callback_action};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponderAction {
    Menu,
    Enable,
    Disable,
    Setup,
    NoMedia,
    NoButtons,
    Confirm,
    Cancel,
    Preview,
    Buttons,
}

impl FixedAction for ResponderAction {
    const MENU: &'static str = "public:auto_responder";
    const ALL: &'static [Self] = &[
        Self::Menu,
        Self::Enable,
        Self::Disable,
        Self::Setup,
        Self::NoMedia,
        Self::NoButtons,
        Self::Confirm,
        Self::Cancel,
        Self::Preview,
        Self::Buttons,
    ];

    fn suffix(self) -> &'static str {
        match self {
            Self::Menu => "",
            Self::Enable => "enable",
            Self::Disable => "disable",
            Self::Setup => "setup",
            Self::NoMedia => "no_media",
            Self::NoButtons => "no_buttons",
            Self::Confirm => "confirm",
            Self::Cancel => "cancel",
            Self::Preview => "preview",
            Self::Buttons => "buttons",
        }
    }
}

impl Action for ResponderAction {
    fn encode(&self) -> String {
        self.encode_fixed()
    }

    fn decode(data: &str) -> Option<Self> {
        Self::decode_fixed(data)
    }
}

callback_action!(ResponderAction);
