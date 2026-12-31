use paperplane::types::Message;

pub fn is_not_command(message: &Message) -> bool {
    !message
        .text
        .as_deref()
        .is_some_and(|text| text.starts_with('/'))
}

const BOT_COMMANDS: [&str; 4] = ["start", "help", "privacy", "admin"];

fn command_name(text: &str) -> Option<&str> {
    let head = text.strip_prefix('/')?.split(' ').next()?;
    head.split('@').next()
}

pub fn is_not_bot_command(message: &Message) -> bool {
    !message
        .text
        .as_deref()
        .and_then(command_name)
        .is_some_and(|name| BOT_COMMANDS.contains(&name))
}
