use paperplane::{Bot, Rate, Retry, Throttle, Token};

use crate::config;
use crate::error::{Error, Result};

const RETRY_ATTEMPTS: i64 = 3;

pub fn build(raw_token: &str) -> Result<Bot> {
    let token = Token::parse(raw_token).map_err(|_| Error::invalid("invalid ISKRA_BOT_TOKEN"))?;
    let rate = Rate::per_second(config::REQUESTS_PER_SECOND)
        .map_err(|error| Error::invalid(format!("request rate: {error}")))?;
    Ok(Bot::builder(token)
        .timeout(config::REQUEST_TIMEOUT)
        .retry(Retry::new().max_attempts(RETRY_ATTEMPTS))
        .throttle(Throttle::new().global(rate))
        .build())
}
