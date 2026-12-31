use paperplane::fsm::FsmError;
use paperplane::{Fsm, States};

#[derive(States, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivacyForm {
    Day,
    Standard,
    Clear,
    Erase,
}

#[derive(States, Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoResponderForm {
    Message,
    OptionalMedia,
    Buttons,
    Confirmation,
}

#[derive(States, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerForm {
    Timezone,
}

#[derive(States, Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnlinerForm {
    Phone,
    Code,
    Password,
}

#[derive(States, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardsForm {
    Chat,
    Command,
    Interval,
}

#[derive(States, Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminForm {
    BanTarget,
    BanReason,
    BanDuration,
    UnbanTarget,
    SearchQuery,
    BroadcastText,
    BroadcastMedia,
    BroadcastButtonChoice,
    BroadcastButtonText,
    BroadcastButtonUrl,
    BroadcastButtonStyle,
    BroadcastConfirmation,
}

pub async fn current<S: States, D>(fsm: &Fsm<S, D>) -> Result<Option<S>, FsmError> {
    match fsm.state().await {
        Err(FsmError::UnknownState { .. }) => Ok(None),
        outcome => outcome,
    }
}
