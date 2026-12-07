//! SMB shares that Atlas opens through the operating system, the way File
//! Explorer's "Map network drive" does. Only the share path and display name
//! are stored here; Windows keeps the sign-in in Credential Manager.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NetworkShare {
    pub name: String,
    /// `\\server\share[\folder]`.
    pub path: String,
    /// Atlas saved this sign-in, so removing the server's last share forgets it.
    #[serde(default)]
    pub saved_credential: bool,
}

impl NetworkShare {
    pub fn server(&self) -> &str {
        server_of(&self.path)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShareParseError {
    Empty,
    /// Only a server was given; Windows opens shares, not servers.
    MissingShare { server: String },
    /// A drive letter or local path rather than a network location.
    NotNetwork,
}

/// Normalize what people paste from File Explorer, other apps or URLs into
/// `\\server\share[\folder]`: `\\nas\media`, `//nas/media`, `nas\media`,
/// `smb://user@nas/media` and `\\?\UNC\nas\media` all qualify.
pub fn parse_share_path(input: &str) -> Result<String, ShareParseError> {
    let text = input.trim().trim_matches('"').trim();
    let lower = text.to_ascii_lowercase();
    let text = ["smb://", "cifs://"]
        .iter()
        .find(|scheme| lower.starts_with(*scheme))
        .map_or(text, |scheme| &text[scheme.len()..]);
    let bytes = text.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(ShareParseError::NotNetwork);
    }
    let mut parts: Vec<&str> = text.split(['\\', '/']).filter(|p| !p.is_empty()).collect();
    if parts.len() >= 2 && parts[0] == "?" && parts[1].eq_ignore_ascii_case("UNC") {
        parts.drain(..2);
    }
    let Some((&server, rest)) = parts.split_first() else {
        return Err(ShareParseError::Empty);
    };
    // URLs may carry `user@` and a port; UNC paths take neither.
    let server = server.rsplit('@').next().unwrap_or(server);
    let server = match server.rsplit_once(':') {
        Some((host, port)) if !host.contains(':') && port.chars().all(|c| c.is_ascii_digit()) => {
            host
        }
        _ => server,
    };
    if rest.is_empty() {
        return Err(ShareParseError::MissingShare {
            server: server.to_string(),
        });
    }
    Ok(format!(r"\\{server}\{}", rest.join(r"\")))
}

/// Server name of a `\\server\share` path.
pub fn server_of(path: &str) -> &str {
    path.trim_start_matches('\\').split('\\').next().unwrap_or_default()
}

/// Default display name: the last folder of the path (`media` for `\\nas\media`).
pub fn default_share_name(path: &str) -> &str {
    path.rsplit('\\').find(|p| !p.is_empty()).unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_every_way_people_write_a_share() {
        for input in [
            r"\\nas\media",
            r"  \\nas\media\  ",
            "//nas/media",
            r"nas\media",
            "smb://nas/media",
            "SMB://bob@nas:445/media",
            r"\\?\UNC\nas\media",
            "\"\\\\nas\\media\"",
        ] {
            assert_eq!(parse_share_path(input).as_deref(), Ok(r"\\nas\media"), "{input}");
        }
        assert_eq!(
            parse_share_path(r"\\192.168.1.20\photos\2024").as_deref(),
            Ok(r"\\192.168.1.20\photos\2024")
        );
    }

    #[test]
    fn explains_inputs_that_are_not_a_share() {
        assert_eq!(parse_share_path("  "), Err(ShareParseError::Empty));
        assert_eq!(
            parse_share_path(r"\\nas"),
            Err(ShareParseError::MissingShare {
                server: "nas".into()
            })
        );
        assert_eq!(parse_share_path(r"Z:\"), Err(ShareParseError::NotNetwork));
    }

    #[test]
    fn derives_server_and_default_name() {
        assert_eq!(server_of(r"\\nas\media\films"), "nas");
        assert_eq!(default_share_name(r"\\nas\media\films"), "films");
        assert_eq!(default_share_name(r"\\nas\media"), "media");
    }
}
