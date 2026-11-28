use std::fmt;

use crate::error::AwapiError;

const MIN_PHONE_DIGITS: usize = 7;
const MAX_PHONE_DIGITS: usize = 15;

const KNOWN_SERVERS: &[&str] = &[
    "s.whatsapp.net",
    "g.us",
    "lid",
    "broadcast",
    "newsletter",
    "c.us",
    "bot",
    "msgr",
    "hosted",
    "hosted.lid",
    "call",
    "interop",
];

/// Classification of a WhatsApp JID by recipient/sender kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JidKind {
    /// Personal phone number JID: `...@s.whatsapp.net`
    Pn,
    /// Linked ID: `...@lid`
    Lid,
    /// Group JID (GID): `...@g.us`
    Group,
    /// Status / broadcast list: `status@broadcast`, `...@broadcast`
    Broadcast,
    /// Channel / newsletter: `...@newsletter`
    Newsletter,
    /// Any other JID server (`@bot`, `@msgr`, etc.)
    Other,
}

impl JidKind {
    pub fn is_direct(self) -> bool {
        matches!(self, JidKind::Pn | JidKind::Lid)
    }

    pub fn is_chat(self) -> bool {
        matches!(self, JidKind::Group | JidKind::Pn | JidKind::Lid)
    }
}

impl fmt::Display for JidKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            JidKind::Pn => "pn",
            JidKind::Lid => "lid",
            JidKind::Group => "group",
            JidKind::Broadcast => "broadcast",
            JidKind::Newsletter => "newsletter",
            JidKind::Other => "other",
        })
    }
}

impl From<&str> for JidKind {
    fn from(jid: &str) -> Self {
        classify_jid(jid)
    }
}

/// Returns the user part of a JID (before `@` and without optional `:device` suffix).
pub fn jid_user(raw: &str) -> Option<&str> {
    let (user_and_dev, _) = raw.trim().split_once('@')?;
    let user = user_and_dev.split(':').next().unwrap_or(user_and_dev);
    (!user.is_empty()).then_some(user)
}

/// Returns the server part of a JID (after `@`).
pub fn jid_server(raw: &str) -> Option<&str> {
    let (_, server) = raw.trim().split_once('@')?;
    (!server.is_empty()).then_some(server)
}

/// Returns `true` if `raw` looks like a valid full WhatsApp JID (`user@server` with a known server).
pub fn is_jid(raw: &str) -> bool {
    let t = raw.trim();
    if t.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((user_and_dev, server)) = t.split_once('@') else {
        return false;
    };
    if user_and_dev.is_empty() || server.contains('@') {
        return false;
    }
    let user = user_and_dev.split(':').next().unwrap_or("");
    if user.is_empty() {
        return false;
    }
    KNOWN_SERVERS.contains(&server)
}

/// Returns `true` if `raw` looks like a bare phone number (`7..=15` ASCII digits, no `@`).
pub fn is_phone_number(raw: &str) -> bool {
    let t = raw.trim();
    if t.is_empty() || t.contains('@') {
        return false;
    }
    let digits = t.chars().filter(|c| c.is_ascii_digit()).count();
    (MIN_PHONE_DIGITS..=MAX_PHONE_DIGITS).contains(&digits)
}

/// Personal phone number JID: `...@s.whatsapp.net`
pub fn is_pn_jid(raw: &str) -> bool {
    jid_server(raw) == Some("s.whatsapp.net")
}

/// Linked ID: `...@lid`
pub fn is_lid_jid(raw: &str) -> bool {
    jid_server(raw) == Some("lid")
}

/// Group JID (GID): `...@g.us`
pub fn is_group_jid(raw: &str) -> bool {
    jid_server(raw) == Some("g.us")
}

/// Status JID: `status@broadcast`
pub fn is_status_jid(raw: &str) -> bool {
    raw.trim() == "status@broadcast"
}

/// Status or broadcast JID: `...@broadcast`
pub fn is_broadcast_jid(raw: &str) -> bool {
    jid_server(raw) == Some("broadcast")
}

/// Channel / newsletter JID: `...@newsletter`
pub fn is_newsletter_jid(raw: &str) -> bool {
    jid_server(raw) == Some("newsletter")
}

/// Classifies a JID string into `JidKind`.
pub fn classify_jid(raw: &str) -> JidKind {
    match jid_server(raw) {
        Some("g.us") => JidKind::Group,
        Some("lid") => JidKind::Lid,
        Some("newsletter") => JidKind::Newsletter,
        Some("broadcast") => JidKind::Broadcast,
        Some("s.whatsapp.net") => JidKind::Pn,
        _ => JidKind::Other,
    }
}

/// Normalizes either a full WhatsApp JID (`...@s.whatsapp.net`, `...@g.us`, `...@lid`, legacy `...@c.us`)
/// or a bare phone number (`79991234567`, `+7 999 123-45-67`) into a canonical JID string.
pub fn normalize_target_jid(raw: &str) -> Result<String, AwapiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AwapiError::InvalidConfig(
            "target jid cannot be empty".into(),
        ));
    }

    if trimmed.contains('@') {
        let normalized = if let Some(stem) = trimmed.strip_suffix("@c.us") {
            format!("{stem}@s.whatsapp.net")
        } else {
            trimmed.to_string()
        };
        if !is_jid(&normalized) {
            return Err(AwapiError::InvalidConfig(format!(
                "invalid jid '{trimmed}'"
            )));
        }
        return Ok(normalized);
    }

    pn_to_jid(trimmed)
}

/// Converts a bare phone number (e.g. `"+7 (999) 123-45-67"`) into `"79991234567@s.whatsapp.net"`.
pub fn pn_to_jid(phone: &str) -> Result<String, AwapiError> {
    let trimmed = phone.trim();
    if trimmed.contains('@') {
        if is_pn_jid(trimmed) {
            return Ok(trimmed.to_string());
        }
        if let Some(stem) = trimmed.strip_suffix("@c.us") {
            let candidate = format!("{stem}@s.whatsapp.net");
            if is_jid(&candidate) {
                return Ok(candidate);
            }
        }
        return Err(AwapiError::InvalidConfig(format!(
            "invalid phone jid '{trimmed}'"
        )));
    }
    let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
    if !(MIN_PHONE_DIGITS..=MAX_PHONE_DIGITS).contains(&digits.len()) {
        return Err(AwapiError::InvalidConfig(format!(
            "invalid phone number '{trimmed}': expected {MIN_PHONE_DIGITS}..={MAX_PHONE_DIGITS} digits, got {}",
            digits.len()
        )));
    }
    Ok(format!("{digits}@s.whatsapp.net"))
}

/// Formats a LID user or JID (`"123456789"` or `"123456789@lid"`) into `"123456789@lid"`.
pub fn lid_to_jid(lid: &str) -> Result<String, AwapiError> {
    let trimmed = lid.trim();
    if trimmed.is_empty() {
        return Err(AwapiError::InvalidConfig("lid cannot be empty".into()));
    }
    if trimmed.contains('@') {
        if is_lid_jid(trimmed) && is_jid(trimmed) {
            return Ok(trimmed.to_string());
        }
        return Err(AwapiError::InvalidConfig(format!(
            "invalid lid jid '{trimmed}'"
        )));
    }
    let candidate = format!("{trimmed}@lid");
    if !is_jid(&candidate) {
        return Err(AwapiError::InvalidConfig(format!(
            "invalid lid '{trimmed}'"
        )));
    }
    Ok(candidate)
}

/// Formats a group ID (GID) or JID (`"120363000000000000"` or `"120363000000000000@g.us"`) into `"...@g.us"`.
pub fn group_to_jid(gid: &str) -> Result<String, AwapiError> {
    let trimmed = gid.trim();
    if trimmed.is_empty() {
        return Err(AwapiError::InvalidConfig(
            "group id cannot be empty".into(),
        ));
    }
    if trimmed.contains('@') {
        if is_group_jid(trimmed) && is_jid(trimmed) {
            return Ok(trimmed.to_string());
        }
        return Err(AwapiError::InvalidConfig(format!(
            "invalid group jid '{trimmed}'"
        )));
    }
    let candidate = format!("{trimmed}@g.us");
    if !is_jid(&candidate) {
        return Err(AwapiError::InvalidConfig(format!(
            "invalid group id '{trimmed}'"
        )));
    }
    Ok(candidate)
}

/// Compares two JIDs or bare user/phone strings by their user part (ignoring `:device` and `@server`).
pub fn same_user(a: &str, b: &str) -> bool {
    fn extract_user(s: &str) -> &str {
        let t = s.trim();
        let before_at = t.split('@').next().unwrap_or(t);
        before_at.split(':').next().unwrap_or(before_at)
    }
    let ua = extract_user(a);
    let ub = extract_user(b);
    !ua.is_empty() && ua == ub
}

/// Masks a JID or phone number for safe logging (e.g. `"7999***4567@s.whatsapp.net"`).
pub fn mask_jid(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    let (user_and_dev, server_part) = match t.split_once('@') {
        Some((u, s)) => (u, Some(s)),
        None => (t, None),
    };
    let user = user_and_dev.split(':').next().unwrap_or(user_and_dev);
    let chars: Vec<char> = user.chars().collect();
    let masked_user = if chars.len() <= 4 {
        "*".repeat(chars.len())
    } else if chars.len() <= 8 {
        let prefix: String = chars[..2].iter().collect();
        let suffix: String = chars[chars.len() - 2..].iter().collect();
        format!("{prefix}***{suffix}")
    } else {
        let prefix: String = chars[..4].iter().collect();
        let suffix: String = chars[chars.len() - 4..].iter().collect();
        format!("{prefix}***{suffix}")
    };

    match server_part {
        Some(s) => format!("{masked_user}@{s}"),
        None => masked_user,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_bare_phone_legacy_and_full_jids() {
        assert_eq!(
            normalize_target_jid("+7 (999) 123-45-67").unwrap(),
            "79991234567@s.whatsapp.net"
        );
        assert_eq!(
            normalize_target_jid("79991234567@c.us").unwrap(),
            "79991234567@s.whatsapp.net"
        );
        assert_eq!(
            normalize_target_jid("120363000000000000@g.us").unwrap(),
            "120363000000000000@g.us"
        );
        assert_eq!(
            normalize_target_jid("123456789@lid").unwrap(),
            "123456789@lid"
        );

        assert!(normalize_target_jid("").is_err());
        assert!(normalize_target_jid("abc").is_err());
        assert!(normalize_target_jid("12345").is_err());
        assert!(normalize_target_jid("1234567890123456").is_err());
        assert!(normalize_target_jid("123456789012345").is_ok());
    }

    #[test]
    fn classifies_and_extracts_jid_parts() {
        assert_eq!(classify_jid("79991234567@s.whatsapp.net"), JidKind::Pn);
        assert_eq!(classify_jid("123456789@lid"), JidKind::Lid);
        assert_eq!(classify_jid("120363000000000000@g.us"), JidKind::Group);
        assert_eq!(classify_jid("status@broadcast"), JidKind::Broadcast);
        assert_eq!(
            classify_jid("120363000000000000@newsletter"),
            JidKind::Newsletter
        );
        assert_eq!(JidKind::from("79991234567@s.whatsapp.net"), JidKind::Pn);

        assert!(JidKind::Pn.is_direct());
        assert!(JidKind::Lid.is_direct());
        assert!(!JidKind::Group.is_direct());
        assert!(JidKind::Group.is_chat());

        assert!(is_pn_jid("79991234567@s.whatsapp.net"));
        assert!(is_lid_jid("123456789@lid"));
        assert!(is_group_jid("120363000000000000@g.us"));
        assert!(is_status_jid("status@broadcast"));
        assert!(is_broadcast_jid("120363000000000000@broadcast"));
        assert!(is_newsletter_jid("120363000000000000@newsletter"));

        assert_eq!(jid_user("79991234567:2@s.whatsapp.net"), Some("79991234567"));
        assert_eq!(jid_server("123456789@lid"), Some("lid"));
    }

    #[test]
    fn builders_and_string_checks_work() {
        assert_eq!(pn_to_jid("79991234567").unwrap(), "79991234567@s.whatsapp.net");
        assert_eq!(lid_to_jid("123456789").unwrap(), "123456789@lid");
        assert_eq!(lid_to_jid("123456789@lid").unwrap(), "123456789@lid");
        assert_eq!(
            group_to_jid("120363000000000000").unwrap(),
            "120363000000000000@g.us"
        );
        assert_eq!(
            group_to_jid("120363000000000000@g.us").unwrap(),
            "120363000000000000@g.us"
        );

        assert!(is_jid("79991234567@s.whatsapp.net"));
        assert!(!is_jid("abc@def"));
        assert!(!is_jid("@lid"));
        assert!(is_phone_number("+7 (999) 123-45-67"));
        assert!(!is_phone_number("120363000000000000@g.us"));

        assert!(same_user("79991234567:2@s.whatsapp.net", "79991234567"));
        assert!(same_user("79991234567@s.whatsapp.net", "79991234567@c.us"));
        assert!(!same_user("79991234567@s.whatsapp.net", "79990000000@s.whatsapp.net"));
        assert!(!same_user("", ""));

        assert_eq!(
            mask_jid("79991234567@s.whatsapp.net"),
            "7999***4567@s.whatsapp.net"
        );
        assert_eq!(mask_jid("123456@lid"), "12***56@lid");
        assert_eq!(mask_jid("1234"), "****");
    }
}
