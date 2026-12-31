mod admin;
mod auto_responder;
mod cards;
mod onliner;
mod privacy;
mod start;
mod stickers;
mod timer;

pub use admin::{AdminAction, BanTerm, BroadcastStyle};
pub use auto_responder::ResponderAction;
pub use cards::CardsAction;
pub use onliner::OnlinerAction;
pub use privacy::PrivacyAction;
pub use start::StartAction;
pub use stickers::StickerAction;
pub use timer::TimerAction;

pub trait Action: Sized {
    fn encode(&self) -> String;

    fn decode(data: &str) -> Option<Self>;
}

fn tail<'a>(data: &'a str, prefix: &str) -> Option<&'a str> {
    data.strip_prefix(prefix)
}

fn numeric_tail<T: std::str::FromStr>(data: &str, prefix: &str) -> Option<T> {
    tail(data, prefix)?.parse().ok()
}

trait FixedAction: Copy + 'static {
    const MENU: &'static str;
    const ALL: &'static [Self];

    fn suffix(self) -> &'static str;

    fn encode_fixed(self) -> String {
        if self.suffix().is_empty() {
            Self::MENU.to_owned()
        } else {
            format!("{}:{}", Self::MENU, self.suffix())
        }
    }

    fn decode_fixed(data: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|action| action.encode_fixed() == data)
    }
}

macro_rules! callback_action {
    ($action:ty) => {
        impl paperplane::types::CallbackData for $action {
            fn pack(&self) -> Result<String, paperplane::types::CallbackDataError> {
                Ok($crate::ui::actions::Action::encode(self))
            }

            fn unpack(data: &str) -> Result<Option<Self>, paperplane::types::CallbackDataError> {
                Ok(<Self as $crate::ui::actions::Action>::decode(data))
            }
        }

        impl paperplane::FromContext for $action {
            fn from_context(
                context: &paperplane::Context,
            ) -> impl std::future::Future<Output = Result<Self, paperplane::Rejection>> + Send {
                std::future::ready(context.extensions().get::<Self>().cloned().ok_or(
                    paperplane::Rejection::MissingField {
                        field: stringify!($action),
                    },
                ))
            }
        }
    };
}

use callback_action;
