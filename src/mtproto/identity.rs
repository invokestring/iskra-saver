use grammers_client::peer::User;

pub const DEFAULT_LABEL: &str = "Пользователь";

fn full_name(first: Option<&str>, last: Option<&str>) -> String {
    [first, last]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn user_full_name(user: &User) -> String {
    full_name(user.first_name(), user.last_name())
}

pub fn account_label(user: &User) -> String {
    if let Some(username) = user.username() {
        return format!("@{username}");
    }
    let name = user_full_name(user);
    if name.is_empty() {
        format!("ID {}", user.id().bare_id_unchecked())
    } else {
        name
    }
}

pub fn display_name(user: &User) -> String {
    let name = user_full_name(user);
    if !name.is_empty() {
        return name;
    }
    user.username().map_or_else(
        || DEFAULT_LABEL.to_owned(),
        |username| format!("@{username}"),
    )
}
