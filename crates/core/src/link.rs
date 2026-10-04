const WEB_SCHEME: &str = "https://";

/// Whether an address from remote data may be handed to the player's browser: an `https` address with a host and nothing but visible ASCII.
pub fn is_web_link(address: &str) -> bool {
    let Some(rest) = address.strip_prefix(WEB_SCHEME) else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host_is_named = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'));
    host_is_named
        && rest
            .chars()
            .all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '\'' | '<' | '>' | '\\' | '`'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_address_is_a_web_link() {
        assert!(is_web_link(
            "https://www.curseforge.com/minecraft/mc-mods/create"
        ));
        assert!(is_web_link("https://example.com"));
        assert!(is_web_link("https://example.com:8443/a?b=c#d"));
    }

    #[test]
    fn anything_else_is_not_handed_to_the_browser() {
        for address in [
            "",
            "https://",
            "https:///path",
            "http://example.com",
            "file:///C:/Windows/System32/calc.exe",
            "javascript:alert(1)",
            "ms-settings:display",
            "C:\\Windows\\System32\\calc.exe",
            " https://example.com",
            "https://example.com/a b",
            "https://example.com/\"& calc",
            "https://user@example.com/",
            "https://example.com/\u{202e}moc",
        ] {
            assert!(!is_web_link(address), "{address}");
        }
    }
}
