use super::{Action, callback_action};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartAction {
    Home,
    Instruction,
    Features,
}

impl Action for StartAction {
    fn encode(&self) -> String {
        match self {
            Self::Home => "public:start_home",
            Self::Instruction => "public:start_instruction",
            Self::Features => "public:features",
        }
        .to_owned()
    }

    fn decode(data: &str) -> Option<Self> {
        match data {
            "public:start_home" => Some(Self::Home),
            "public:start_instruction" => Some(Self::Instruction),
            "public:features" => Some(Self::Features),
            _ => None,
        }
    }
}

callback_action!(StartAction);
