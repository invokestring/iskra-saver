pub mod admin;
pub mod auto_responder;
pub mod business;
pub mod cards;
mod filters;
pub mod guard;
pub mod onliner;
mod privacy;
pub mod start;
pub mod states;
pub mod stickers;
pub mod timer;

use paperplane::Router;

pub fn router() -> Router {
    Router::new()
        .include(privacy::router())
        .include(admin::router())
        .include(start::router())
        .include(auto_responder::router())
        .include(timer::router())
        .include(onliner::router())
        .include(cards::router())
        .include(stickers::router())
        .include(start::fallback_router())
        .include(business::router())
}
