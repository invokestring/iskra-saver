use super::{Action, callback_action, tail};
use crate::util::timer_name::{TimerFormat, TimerPosition};

const MENU: &str = "public:timer";
const FORMAT_PREFIX: &str = "public:timer:format:";
const POSITION_PREFIX: &str = "public:timer:position:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerAction {
    Menu,
    Setup,
    Enable,
    Disable,
    Format(TimerFormat),
    Position(TimerPosition),
}

impl Action for TimerAction {
    fn encode(&self) -> String {
        match self {
            Self::Menu => MENU.to_owned(),
            Self::Setup => format!("{MENU}:setup"),
            Self::Enable => format!("{MENU}:enable"),
            Self::Disable => format!("{MENU}:disable"),
            Self::Format(format) => format!("{FORMAT_PREFIX}{}", format.key()),
            Self::Position(position) => format!("{POSITION_PREFIX}{}", position.key()),
        }
    }

    fn decode(data: &str) -> Option<Self> {
        if let Some(key) = tail(data, FORMAT_PREFIX) {
            return TimerFormat::parse(key).map(Self::Format);
        }
        if let Some(key) = tail(data, POSITION_PREFIX) {
            return TimerPosition::parse(key).map(Self::Position);
        }
        match tail(data, MENU)? {
            "" => Some(Self::Menu),
            ":setup" => Some(Self::Setup),
            ":enable" => Some(Self::Enable),
            ":disable" => Some(Self::Disable),
            _ => None,
        }
    }
}

callback_action!(TimerAction);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_every_action() {
        let actions = [
            TimerAction::Menu,
            TimerAction::Setup,
            TimerAction::Enable,
            TimerAction::Disable,
            TimerAction::Format(TimerFormat::Round),
            TimerAction::Format(TimerFormat::Plain12),
            TimerAction::Format(TimerFormat::Square12),
            TimerAction::Format(TimerFormat::Round12),
            TimerAction::Position(TimerPosition::End),
        ];
        for action in actions {
            assert_eq!(TimerAction::decode(&action.encode()), Some(action));
        }
        assert_eq!(
            TimerAction::Format(TimerFormat::Square).encode(),
            "public:timer:format:square"
        );
        assert_eq!(TimerAction::decode("public:timers"), None);
    }
}
