use super::{Action, callback_action, tail};

const MENU: &str = "public:onliner";
const DIGIT_PREFIX: &str = "public:onliner:code:digit:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnlinerAction {
    Menu,
    Setup,
    Enable,
    Disable,
    Cancel,
    CodeDigit(char),
    CodeBackspace,
    CodeClear,
    CodeSubmit,
    AuthorizeForCards,
}

impl OnlinerAction {
    const FIXED: [Self; 9] = [
        Self::Menu,
        Self::Setup,
        Self::Enable,
        Self::Disable,
        Self::Cancel,
        Self::CodeBackspace,
        Self::CodeClear,
        Self::CodeSubmit,
        Self::AuthorizeForCards,
    ];

    pub fn is_code_input(self) -> bool {
        matches!(
            self,
            Self::CodeDigit(_) | Self::CodeBackspace | Self::CodeClear | Self::CodeSubmit
        )
    }
}

impl Action for OnlinerAction {
    fn encode(&self) -> String {
        match self {
            Self::Menu => MENU.to_owned(),
            Self::Setup => format!("{MENU}:setup"),
            Self::Enable => format!("{MENU}:enable"),
            Self::Disable => format!("{MENU}:disable"),
            Self::Cancel => format!("{MENU}:cancel"),
            Self::CodeDigit(digit) => format!("{DIGIT_PREFIX}{digit}"),
            Self::CodeBackspace => format!("{MENU}:code:backspace"),
            Self::CodeClear => format!("{MENU}:code:clear"),
            Self::CodeSubmit => format!("{MENU}:code:submit"),
            Self::AuthorizeForCards => "public:cards:auth".to_owned(),
        }
    }

    fn decode(data: &str) -> Option<Self> {
        if let Some(digit) = tail(data, DIGIT_PREFIX) {
            let mut chars = digit.chars();
            return match (chars.next(), chars.next()) {
                (Some(digit), None) if digit.is_ascii_digit() => Some(Self::CodeDigit(digit)),
                _ => None,
            };
        }
        Self::FIXED
            .into_iter()
            .find(|action| action.encode() == data)
    }
}

callback_action!(OnlinerAction);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_actions() {
        for action in OnlinerAction::FIXED
            .into_iter()
            .chain([OnlinerAction::CodeDigit('7')])
        {
            assert_eq!(OnlinerAction::decode(&action.encode()), Some(action));
        }
        assert_eq!(
            OnlinerAction::AuthorizeForCards.encode(),
            "public:cards:auth"
        );
        assert_eq!(OnlinerAction::decode("public:onliner:code:digit:12"), None);
    }
}
