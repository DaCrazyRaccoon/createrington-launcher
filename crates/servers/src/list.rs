use std::{io, path::Path};

use tokio::io::AsyncReadExt;

use crate::{
    nbt::{self, FormatError, Tag},
    MAX_ICON_BASE64,
};

/// The file the game keeps its server list in, inside the game folder.
pub(crate) const SERVERS_FILE: &str = "servers.dat";
const MAX_FILE_SIZE: u64 = 8 * 1024 * 1024;
/// The entries taken from one list, the first ones: far more than a player keeps, and what bounds the rows of the page and the servers asked.
pub(crate) const MAX_LISTED: usize = 100;
const MAX_NAME_CHARS: usize = 64;
const MAX_ADDRESS_BYTES: usize = 260;

/// One entry of the game's server list, as much of it as the launcher takes: an entry may hold 64 KiB in each of its texts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListedServer {
    /// The first `MAX_NAME_CHARS` characters of the name.
    pub name: String,
    /// The address as the game stores it.
    pub address: String,
    /// The server's icon as the game last saw it: a PNG as base64, none when it is longer than `MAX_ICON_BASE64`.
    pub icon: Option<String>,
}

/// The servers the game shows in its multiplayer screen: the entries of its list, without the ones it hides because they were reached through Direct Connect and the ones whose address is longer than any address. Only the first `MAX_LISTED` are taken.
pub(crate) fn read_server_list(bytes: &[u8]) -> Result<Vec<ListedServer>, FormatError> {
    let (_, root) = nbt::read(bytes)?;
    let entries = root
        .as_compound()
        .and_then(|root| root.get("servers"))
        .and_then(Tag::as_list)
        .unwrap_or(&[]);
    let mut shown = entries
        .iter()
        .filter_map(Tag::as_compound)
        .filter(|entry| entry.get("hidden").and_then(Tag::as_byte) != Some(1))
        .filter_map(|entry| {
            let address = entry.get("ip")?.as_str()?.trim();
            if address.is_empty() || address.len() > MAX_ADDRESS_BYTES {
                return None;
            }
            let name = entry
                .get("name")
                .and_then(Tag::as_str)
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or(address);
            Some(ListedServer {
                name: name.chars().take(MAX_NAME_CHARS).collect(),
                address: address.to_owned(),
                icon: entry
                    .get("icon")
                    .and_then(Tag::as_str)
                    .filter(|icon| !icon.is_empty() && icon.len() <= MAX_ICON_BASE64)
                    .map(str::to_owned),
            })
        });
    let listed = shown.by_ref().take(MAX_LISTED).collect();
    if shown.next().is_some() {
        log::warn!("a server list has more than {MAX_LISTED} entries, the rest is left out");
    }
    Ok(listed)
}

/// The server list of the game folder `folder`. A folder without the file has no servers.
pub(crate) async fn load(folder: &Path) -> Result<Vec<ListedServer>, ListError> {
    let path = folder.join(SERVERS_FILE);
    let file = match tokio::fs::File::open(&path).await {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(ListError::Read(error)),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE_SIZE + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(ListError::Read)?;
    if bytes.len() as u64 > MAX_FILE_SIZE {
        return Err(ListError::TooLarge);
    }
    Ok(read_server_list(&bytes)?)
}

#[derive(Debug, thiserror::Error)]
pub enum ListError {
    #[error("the server list could not be read")]
    Read(#[source] io::Error),
    #[error("the server list could not be understood: {0}")]
    Format(#[from] FormatError),
    #[error("the server list is larger than any the game writes")]
    TooLarge,
}

#[cfg(test)]
pub(crate) mod tests {
    use launcher_testing::Scratch;

    use super::*;
    use crate::nbt::tests::string;

    fn entry(fields: &[(&str, &str)], hidden: Option<i8>) -> Vec<u8> {
        let mut bytes = Vec::new();
        for (name, value) in fields {
            bytes.push(8);
            bytes.extend(string(name));
            bytes.extend(string(value));
        }
        if let Some(hidden) = hidden {
            bytes.push(1);
            bytes.extend(string("hidden"));
            bytes.push(hidden as u8);
        }
        bytes.push(0);
        bytes
    }

    pub(crate) fn file(entries: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = vec![10];
        bytes.extend(string(""));
        bytes.push(9);
        bytes.extend(string("servers"));
        bytes.push(10);
        bytes.extend((entries.len() as i32).to_be_bytes());
        for entry in entries {
            bytes.extend(entry);
        }
        bytes.push(0);
        bytes
    }

    #[test]
    fn the_games_list_is_read_in_order_without_hidden_entries() {
        let bytes = file(&[
            entry(
                &[
                    ("name", "Test Server"),
                    ("ip", "mc-test.createrington.com"),
                    ("icon", "aWNvbg=="),
                ],
                Some(0),
            ),
            entry(&[("name", "Direct"), ("ip", "1.2.3.4")], Some(1)),
            entry(&[("ip", " mc.createrington.com "), ("icon", "")], None),
            entry(&[("name", "No address")], None),
        ]);

        assert_eq!(
            read_server_list(&bytes).unwrap(),
            [
                ListedServer {
                    name: "Test Server".into(),
                    address: "mc-test.createrington.com".into(),
                    icon: Some("aWNvbg==".into()),
                },
                ListedServer {
                    name: "mc.createrington.com".into(),
                    address: "mc.createrington.com".into(),
                    icon: None,
                },
            ]
        );
    }

    #[test]
    fn a_list_longer_than_any_a_player_keeps_is_cut_after_its_first_entries() {
        let mut entries = vec![entry(&[("ip", "hidden.example")], Some(1))];
        entries.extend((0..5000).map(|n| entry(&[("ip", &format!("{n}.example"))], None)));

        let listed = read_server_list(&file(&entries)).unwrap();

        assert_eq!(listed.len(), MAX_LISTED);
        assert_eq!(listed[0].address, "0.example");
        assert_eq!(listed[MAX_LISTED - 1].address, "99.example");
    }

    #[test]
    fn an_entry_gives_no_more_than_a_row_shows() {
        let long_name = "é".repeat(1000);
        let largest_icon = "A".repeat(MAX_ICON_BASE64);
        let too_large_icon = "A".repeat(MAX_ICON_BASE64 + 1);
        let longest_address = format!("{}.example", "a".repeat(MAX_ADDRESS_BYTES - 8));
        let too_long_address = format!("{}.example", "a".repeat(MAX_ADDRESS_BYTES - 7));
        let bytes = file(&[
            entry(
                &[
                    ("name", &long_name),
                    ("ip", "a.example"),
                    ("icon", &too_large_icon),
                ],
                None,
            ),
            entry(&[("ip", &too_long_address)], None),
            entry(&[("ip", &longest_address), ("icon", &largest_icon)], None),
        ]);

        let listed = read_server_list(&bytes).unwrap();

        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].name, "é".repeat(MAX_NAME_CHARS));
        assert_eq!(listed[0].icon, None);
        assert_eq!(listed[1].address, longest_address);
        assert_eq!(listed[1].name, "a".repeat(MAX_NAME_CHARS));
        assert_eq!(listed[1].icon, Some(largest_icon));
    }

    #[test]
    fn a_name_with_an_emoji_is_read_as_the_player_typed_it() {
        let bytes = file(&[entry(
            &[("name", "Base \u{1F3E0} caf\u{e9}"), ("ip", "a.example")],
            None,
        )]);
        assert_eq!(
            read_server_list(&bytes).unwrap()[0].name,
            "Base \u{1F3E0} caf\u{e9}"
        );
    }

    #[test]
    fn a_file_without_a_list_has_no_servers() {
        let mut bytes = vec![10];
        bytes.extend(string(""));
        bytes.push(0);
        assert_eq!(read_server_list(&bytes).unwrap(), []);
    }

    #[test]
    fn the_shipped_list_of_the_pack_is_read() {
        let servers = read_server_list(include_bytes!("fixtures/servers.dat")).unwrap();
        let addresses: Vec<_> = servers
            .iter()
            .map(|server| server.address.as_str())
            .collect();
        assert_eq!(
            addresses,
            ["mc-test.createrington.com", "mc.createrington.com"]
        );
        assert!(servers.iter().all(|server| server.icon.is_some()));
    }

    #[tokio::test]
    async fn a_folder_without_the_file_has_no_servers() {
        let dir = Scratch::new("servers-file");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(load(&dir).await.unwrap(), []);

        std::fs::write(
            dir.join(SERVERS_FILE),
            file(&[entry(&[("ip", "a.example")], None)]),
        )
        .unwrap();
        assert_eq!(load(&dir).await.unwrap()[0].address, "a.example");

        std::fs::write(dir.join(SERVERS_FILE), [0x1f, 0x8b]).unwrap();
        assert!(matches!(
            load(&dir).await,
            Err(ListError::Format(FormatError::Compressed))
        ));

        let mut too_large = file(&[entry(&[("ip", "a.example")], None)]);
        too_large.resize(MAX_FILE_SIZE as usize + 1, 0);
        std::fs::write(dir.join(SERVERS_FILE), too_large).unwrap();
        assert!(matches!(load(&dir).await, Err(ListError::TooLarge)));
    }
}
