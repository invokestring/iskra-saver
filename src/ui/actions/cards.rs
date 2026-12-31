use super::{Action, callback_action, numeric_tail};

const MENU: &str = "public:cards";
const ITEM_PREFIX: &str = "public:cards:item:";
const ENABLE_PREFIX: &str = "public:cards:enable:";
const DISABLE_PREFIX: &str = "public:cards:disable:";
const DELETE_PREFIX: &str = "public:cards:delete:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardsAction {
    Menu,
    Add,
    Item(u64),
    Enable(u64),
    Disable(u64),
    Delete(u64),
}

type Targeted = (&'static str, fn(u64) -> CardsAction);

impl CardsAction {
    const TARGETED: [Targeted; 4] = [
        (ITEM_PREFIX, Self::Item),
        (ENABLE_PREFIX, Self::Enable),
        (DISABLE_PREFIX, Self::Disable),
        (DELETE_PREFIX, Self::Delete),
    ];
}

impl Action for CardsAction {
    fn encode(&self) -> String {
        match self {
            Self::Menu => MENU.to_owned(),
            Self::Add => format!("{MENU}:add"),
            Self::Item(id) => format!("{ITEM_PREFIX}{id}"),
            Self::Enable(id) => format!("{ENABLE_PREFIX}{id}"),
            Self::Disable(id) => format!("{DISABLE_PREFIX}{id}"),
            Self::Delete(id) => format!("{DELETE_PREFIX}{id}"),
        }
    }

    fn decode(data: &str) -> Option<Self> {
        if let Some(action) = Self::TARGETED
            .iter()
            .find_map(|(prefix, build)| numeric_tail(data, prefix).map(build))
        {
            return Some(action);
        }
        [Self::Menu, Self::Add]
            .into_iter()
            .find(|action| action.encode() == data)
    }
}

callback_action!(CardsAction);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_actions() {
        let actions = [
            CardsAction::Menu,
            CardsAction::Add,
            CardsAction::Item(3),
            CardsAction::Enable(4),
            CardsAction::Disable(5),
            CardsAction::Delete(6),
        ];
        for action in actions {
            assert_eq!(CardsAction::decode(&action.encode()), Some(action));
        }
        assert_eq!(CardsAction::decode("public:cards:item:-1"), None);
    }
}
