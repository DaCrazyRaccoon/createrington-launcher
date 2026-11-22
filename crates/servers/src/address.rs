use std::fmt;

/// The port a Minecraft server listens on when none is given.
pub(crate) const DEFAULT_PORT: u16 = 25565;

/// A server address as a player types it or the game stores it: a host, and a port when it is not the default one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ServerAddress {
    pub host: String,
    pub port: Option<u16>,
}

/// Why a text is no server address. The text is what the player reads.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidAddress {
    #[error("Enter the address of the server.")]
    Empty,
    #[error("The address cannot hold spaces or slashes.")]
    BadCharacter,
    #[error("The port has to be a number from 1 to 65535.")]
    BadPort,
}

impl ServerAddress {
    /// Reads `host`, `host:port`, `[v6]:port` or a bare IPv6 address. The host is lowercased, spaces around it are dropped, and the default port counts as no port.
    pub fn parse(text: &str) -> Result<Self, InvalidAddress> {
        let text = text.trim();
        if text.is_empty() {
            return Err(InvalidAddress::Empty);
        }
        if text.chars().any(|c| c.is_whitespace() || c == '/') {
            return Err(InvalidAddress::BadCharacter);
        }
        let (host, port) = match text.strip_prefix('[') {
            Some(rest) => {
                let end = rest.find(']').ok_or(InvalidAddress::BadCharacter)?;
                let port = match &rest[end + 1..] {
                    "" => None,
                    after => Some(after.strip_prefix(':').ok_or(InvalidAddress::BadPort)?),
                };
                (&rest[..end], port)
            }
            None => match text.matches(':').count() {
                0 => (text, None),
                1 => {
                    let (host, port) = text.split_once(':').unwrap_or((text, ""));
                    (host, Some(port))
                }
                _ => (text, None),
            },
        };
        if host.is_empty() {
            return Err(InvalidAddress::Empty);
        }
        let port = match port {
            None => None,
            Some(text) => Some(
                text.parse::<u16>()
                    .ok()
                    .filter(|port| *port != 0)
                    .ok_or(InvalidAddress::BadPort)?,
            ),
        };
        Ok(Self {
            host: host.to_ascii_lowercase(),
            port: port.filter(|port| *port != DEFAULT_PORT),
        })
    }

    /// The address as the game writes it and this launcher stores it: `host`, or `host:port` for another port than the default. Every server is told apart by it.
    pub(crate) fn key(&self) -> String {
        self.to_string()
    }

    pub(crate) fn port_or_default(&self) -> u16 {
        self.port.unwrap_or(DEFAULT_PORT)
    }

    /// Whether a DNS service record may decide where the server really listens, as the game asks when no port was given.
    pub(crate) fn uses_srv(&self) -> bool {
        self.port.is_none() && self.host.parse::<std::net::IpAddr>().is_err()
    }
}

impl fmt::Display for ServerAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bare_v6 = self.host.contains(':');
        match (self.port, bare_v6) {
            (Some(port), true) => write!(f, "[{}]:{port}", self.host),
            (Some(port), false) => write!(f, "{}:{port}", self.host),
            (None, _) => f.write_str(&self.host),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> ServerAddress {
        ServerAddress::parse(text).unwrap()
    }

    #[test]
    fn host_alone_has_no_port_and_the_default_port_counts_as_none() {
        assert_eq!(
            parsed("mc.createrington.com"),
            ServerAddress {
                host: "mc.createrington.com".into(),
                port: None
            }
        );
        assert_eq!(parsed("mc.createrington.com:25565").port, None);
        assert_eq!(parsed("mc.createrington.com:25566").port, Some(25566));
        assert_eq!(parsed("mc.createrington.com").port_or_default(), 25565);
    }

    #[test]
    fn key_is_lowercase_trimmed_and_without_the_default_port() {
        assert_eq!(
            parsed("  MC.Createrington.com:25565 ").key(),
            "mc.createrington.com"
        );
        assert_eq!(
            parsed("Play.Example.org:1234").key(),
            "play.example.org:1234"
        );
        assert_eq!(parsed("[::1]:25566").key(), "[::1]:25566");
        assert_eq!(parsed("::1").key(), "::1");
        assert_eq!(parsed("[2001:db8::1]").key(), "2001:db8::1");
    }

    #[test]
    fn only_a_host_name_without_a_port_asks_for_a_service_record() {
        assert!(parsed("mc.createrington.com").uses_srv());
        assert!(!parsed("mc.createrington.com:25566").uses_srv());
        assert!(!parsed("127.0.0.1").uses_srv());
        assert!(!parsed("::1").uses_srv());
    }

    #[test]
    fn what_is_no_address_is_refused_with_a_reason() {
        assert_eq!(ServerAddress::parse("  "), Err(InvalidAddress::Empty));
        assert_eq!(ServerAddress::parse(":25565"), Err(InvalidAddress::Empty));
        assert_eq!(
            ServerAddress::parse("mc.example.com/path"),
            Err(InvalidAddress::BadCharacter)
        );
        assert_eq!(
            ServerAddress::parse("mc example.com"),
            Err(InvalidAddress::BadCharacter)
        );
        assert_eq!(
            ServerAddress::parse("[::1"),
            Err(InvalidAddress::BadCharacter)
        );
        for bad in [
            "mc.example.com:",
            "mc.example.com:0",
            "mc.example.com:70000",
            "mc.example.com:abc",
            "[::1]25565",
        ] {
            assert_eq!(
                ServerAddress::parse(bad),
                Err(InvalidAddress::BadPort),
                "{bad}"
            );
        }
    }
}
