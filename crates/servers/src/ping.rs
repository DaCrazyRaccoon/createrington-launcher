use std::{io, time::Duration};

use serde_json::Value;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

use crate::{
    heads,
    motd::{self, StyledText},
    MAX_ICON_BASE64, PNG_DATA_URL,
};

// Any version does: a server answers a status request whatever the handshake says, so this follows no Minecraft release.
const PROTOCOL_VERSION: i32 = 767;
const HANDSHAKE: i32 = 0;
const STATUS_REQUEST: i32 = 0;
const NEXT_STATE_STATUS: i32 = 1;
const MAX_PACKET: usize = 1024 * 1024;
const MAX_VARINT_BYTES: u32 = 5;
const MAX_SAMPLE: usize = 12;
const MAX_NAME_CHARS: usize = 32;

/// What a server says about itself when asked without a login, as its multiplayer screen shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Status {
    pub online: u32,
    pub max: u32,
    /// Some of the players online, as far as the server tells: the first few with a player's ID and a name no longer than a player's.
    pub sample: Vec<SampledPlayer>,
    /// The server's icon as a `data:` address of a PNG, none when it is longer than any icon the game takes.
    pub favicon: Option<String>,
    pub version: Option<String>,
    /// The message of the day, its first lines with the formatting the game draws, as `motd::lines_of` keeps them.
    pub motd: Vec<Vec<StyledText>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SampledPlayer {
    pub name: String,
    pub uuid: String,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum PingError {
    #[error("the server did not answer in time")]
    Timeout,
    #[error("the server could not be reached: {0}")]
    Connect(#[source] io::Error),
    #[error("the connection broke: {0}")]
    Io(#[source] io::Error),
    #[error("the server answered with something that is no status")]
    BadAnswer,
}

/// Asks the server at `target` for its status, the way the game's multiplayer screen does: a handshake naming the address the player typed, `named`, then a status request. The whole exchange has to finish within `timeout`.
pub(crate) async fn ping(
    named: (&str, u16),
    target: (&str, u16),
    timeout: Duration,
) -> Result<Status, PingError> {
    tokio::time::timeout(timeout, exchange(named, target))
        .await
        .map_err(|_| PingError::Timeout)?
}

async fn exchange(named: (&str, u16), target: (&str, u16)) -> Result<Status, PingError> {
    let mut stream = TcpStream::connect(target)
        .await
        .map_err(PingError::Connect)?;
    let mut handshake = Vec::new();
    write_varint(&mut handshake, HANDSHAKE);
    write_varint(&mut handshake, PROTOCOL_VERSION);
    write_string(&mut handshake, named.0);
    handshake.extend(named.1.to_be_bytes());
    write_varint(&mut handshake, NEXT_STATE_STATUS);
    let mut request = Vec::new();
    write_varint(&mut request, STATUS_REQUEST);
    let mut sent = packet(&handshake);
    sent.extend(packet(&request));
    stream.write_all(&sent).await.map_err(PingError::Io)?;

    let answer = read_packet(&mut stream).await?;
    let mut answer = answer.as_slice();
    if read_varint(&mut answer)? != STATUS_REQUEST {
        return Err(PingError::BadAnswer);
    }
    let json = read_string(&mut answer)?;
    parse(&json)
}

fn parse(json: &str) -> Result<Status, PingError> {
    let answer: Value = serde_json::from_str(json).map_err(|_| PingError::BadAnswer)?;
    if !answer.is_object() {
        return Err(PingError::BadAnswer);
    }
    let players = answer.get("players");
    let count = |field: &str| {
        players
            .and_then(|players| players.get(field))
            .and_then(Value::as_i64)
            .and_then(|count| u32::try_from(count).ok())
            .unwrap_or(0)
    };
    Ok(Status {
        online: count("online"),
        max: count("max"),
        sample: players
            .and_then(|players| players.get("sample"))
            .and_then(Value::as_array)
            .map(|entries| {
                entries
                    .iter()
                    .filter_map(sampled)
                    .take(MAX_SAMPLE)
                    .collect()
            })
            .unwrap_or_default(),
        favicon: answer
            .get("favicon")
            .and_then(Value::as_str)
            .filter(|favicon| {
                let icon = favicon.strip_prefix(PNG_DATA_URL);
                icon.is_some_and(|icon| icon.len() <= MAX_ICON_BASE64)
            })
            .map(str::to_owned),
        version: answer
            .get("version")
            .and_then(|version| version.get("name"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        motd: answer
            .get("description")
            .map(motd::lines_of)
            .unwrap_or_default(),
    })
}

fn sampled(entry: &Value) -> Option<SampledPlayer> {
    let name = entry.get("name")?.as_str()?;
    let uuid = entry
        .get("id")?
        .as_str()?
        .replace('-', "")
        .to_ascii_lowercase();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS || !heads::is_uuid(&uuid) {
        return None;
    }
    Some(SampledPlayer {
        name: name.to_owned(),
        uuid,
    })
}

fn packet(data: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(data.len() + 5);
    write_varint(&mut bytes, data.len() as i32);
    bytes.extend_from_slice(data);
    bytes
}

fn write_varint(out: &mut Vec<u8>, value: i32) {
    let mut rest = value as u32;
    loop {
        let byte = (rest & 0x7f) as u8;
        rest >>= 7;
        if rest == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn write_string(out: &mut Vec<u8>, text: &str) {
    write_varint(out, text.len() as i32);
    out.extend_from_slice(text.as_bytes());
}

fn read_varint(bytes: &mut &[u8]) -> Result<i32, PingError> {
    let mut value = 0u32;
    for position in 0..MAX_VARINT_BYTES {
        let (byte, rest) = bytes.split_first().ok_or(PingError::BadAnswer)?;
        *bytes = rest;
        value |= u32::from(byte & 0x7f) << (7 * position);
        if byte & 0x80 == 0 {
            return Ok(value as i32);
        }
    }
    Err(PingError::BadAnswer)
}

fn read_string(bytes: &mut &[u8]) -> Result<String, PingError> {
    let length = usize::try_from(read_varint(bytes)?).map_err(|_| PingError::BadAnswer)?;
    let (text, rest) = bytes.split_at_checked(length).ok_or(PingError::BadAnswer)?;
    *bytes = rest;
    String::from_utf8(text.to_vec()).map_err(|_| PingError::BadAnswer)
}

async fn read_packet(stream: &mut TcpStream) -> Result<Vec<u8>, PingError> {
    let mut length = 0u32;
    for position in 0..MAX_VARINT_BYTES {
        let byte = stream.read_u8().await.map_err(PingError::Io)?;
        length |= u32::from(byte & 0x7f) << (7 * position);
        if byte & 0x80 == 0 {
            break;
        }
        if position == MAX_VARINT_BYTES - 1 {
            return Err(PingError::BadAnswer);
        }
    }
    let length = usize::try_from(length).map_err(|_| PingError::BadAnswer)?;
    if length == 0 || length > MAX_PACKET {
        return Err(PingError::BadAnswer);
    }
    let mut data = vec![0u8; length];
    stream.read_exact(&mut data).await.map_err(PingError::Io)?;
    Ok(data)
}

#[cfg(test)]
pub(crate) mod tests {
    use tokio::net::TcpListener;

    use super::*;
    use crate::address::DEFAULT_PORT;

    const TIMEOUT: Duration = Duration::from_secs(5);

    /// A server that answers one status request with `json`, after checking that the handshake names `expected_host` and `expected_port` (its own port when `None`).
    pub(crate) async fn fake_server(
        json: &'static str,
        expected_host: &'static str,
        expected_port: Option<u16>,
    ) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let handshake = read_packet(&mut stream).await.unwrap();
            let mut rest = handshake.as_slice();
            assert_eq!(read_varint(&mut rest).unwrap(), HANDSHAKE);
            assert_eq!(read_varint(&mut rest).unwrap(), PROTOCOL_VERSION);
            assert_eq!(read_string(&mut rest).unwrap(), expected_host);
            assert_eq!(rest.len(), 3);
            assert_eq!(
                u16::from_be_bytes([rest[0], rest[1]]),
                expected_port.unwrap_or(port)
            );
            assert_eq!(rest[2], NEXT_STATE_STATUS as u8);
            let request = read_packet(&mut stream).await.unwrap();
            assert_eq!(request, [STATUS_REQUEST as u8]);
            let mut answer = Vec::new();
            write_varint(&mut answer, 0);
            write_string(&mut answer, json);
            stream.write_all(&packet(&answer)).await.unwrap();
        });
        port
    }

    #[tokio::test]
    async fn a_server_answers_its_status_to_the_handshake_of_the_game() {
        let port = fake_server(
            r#"{"version":{"name":"NeoForge 21.1.249","protocol":767},"players":{"max":40,"online":2,"sample":[{"name":"matej","id":"069a79f4-44e9-4726-a5be-fca90e38aaf5"},{"name":"","id":"x"}]},"description":{"text":"Welcome"},"favicon":"data:image/png;base64,aWNvbg=="}"#,
            "mc.createrington.com",
            Some(DEFAULT_PORT),
        )
        .await;

        let status = ping(
            ("mc.createrington.com", DEFAULT_PORT),
            ("127.0.0.1", port),
            TIMEOUT,
        )
        .await
        .unwrap();

        assert_eq!(
            status,
            Status {
                online: 2,
                max: 40,
                sample: vec![SampledPlayer {
                    name: "matej".into(),
                    uuid: "069a79f444e94726a5befca90e38aaf5".into()
                }],
                favicon: Some("data:image/png;base64,aWNvbg==".into()),
                version: Some("NeoForge 21.1.249".into()),
                motd: vec![vec![StyledText {
                    text: "Welcome".into(),
                    ..StyledText::default()
                }]],
            }
        );
    }

    #[tokio::test]
    async fn a_status_without_players_or_icon_is_still_a_status() {
        let port = fake_server(
            r#"{"description":"hi","favicon":"not-a-png"}"#,
            "a.example",
            Some(26980),
        )
        .await;
        let status = ping(("a.example", 26980), ("127.0.0.1", port), TIMEOUT)
            .await
            .unwrap();
        assert_eq!(
            status,
            Status {
                motd: vec![vec![StyledText {
                    text: "hi".into(),
                    ..StyledText::default()
                }]],
                ..Status::default()
            }
        );
    }

    #[tokio::test]
    async fn a_server_that_is_not_there_or_talks_nonsense_is_an_error() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        assert!(matches!(
            ping(("a.example", DEFAULT_PORT), ("127.0.0.1", port), TIMEOUT).await,
            Err(PingError::Connect(_))
        ));

        let port = fake_server("{not json", "a.example", Some(DEFAULT_PORT)).await;
        assert!(matches!(
            ping(("a.example", DEFAULT_PORT), ("127.0.0.1", port), TIMEOUT).await,
            Err(PingError::BadAnswer)
        ));

        let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = silent.local_addr().unwrap().port();
        let keep = tokio::spawn(async move {
            let (stream, _) = silent.accept().await.unwrap();
            tokio::time::sleep(Duration::from_secs(10)).await;
            drop(stream);
        });
        assert!(matches!(
            ping(
                ("a.example", DEFAULT_PORT),
                ("127.0.0.1", port),
                Duration::from_millis(200)
            )
            .await,
            Err(PingError::Timeout)
        ));
        keep.abort();
    }

    #[test]
    fn counts_and_samples_of_any_shape_are_read_and_only_players_are_kept() {
        let odd = parse(
            r#"{"players":{"max":-1,"online":"many","sample":null},"description":null,"version":"x"}"#,
        )
        .unwrap();
        assert_eq!(odd, Status::default());

        let mut entries: Vec<String> = (1..=20)
            .map(|n| format!(r#"{{"name":"player{n}","id":"{n:032x}"}}"#))
            .collect();
        entries.insert(
            0,
            r#"{"name":"§7Players are hidden","id":"00000000-0000-0000-0000-000000000000"}"#.into(),
        );
        entries.insert(1, r#"{"name":"anonymous","id":"not-an-id"}"#.into());
        entries.insert(2, r#"{"name":null,"id":null}"#.into());
        entries.insert(3, r#"{"id":"069a79f444e94726a5befca90e38aaf5"}"#.into());
        let json = format!(
            r#"{{"players":{{"online":2,"max":3,"sample":[{}]}}}}"#,
            entries.join(",")
        );
        let status = parse(&json).unwrap();
        assert_eq!((status.online, status.max), (2, 3));
        assert_eq!(status.sample.len(), MAX_SAMPLE);
        assert_eq!(status.sample[0].name, "player1");
        assert!(status
            .sample
            .iter()
            .all(|player| heads::is_uuid(&player.uuid)));

        assert!(matches!(parse("[1]"), Err(PingError::BadAnswer)));
        assert!(matches!(parse("{not json"), Err(PingError::BadAnswer)));
    }

    #[test]
    fn an_answer_as_large_as_a_packet_is_kept_small() {
        let unit = "§aA§cB";
        let description = unit.repeat(MAX_PACKET / unit.len());
        let json = serde_json::json!({ "description": description }).to_string();
        let motd = parse(&json).unwrap().motd;
        let runs: usize = motd.iter().map(Vec::len).sum();
        let kept = serde_json::to_string(&motd).unwrap().len();
        assert!(kept < 64 * 1024, "{kept} bytes in {runs} runs");
        assert_eq!(motd.len(), 1);
        assert_eq!(runs, motd::LINE_CHARS_KEPT);

        let lines = "§aA§cB\n".repeat(MAX_PACKET / 9);
        let json = serde_json::json!({ "description": lines }).to_string();
        let motd = parse(&json).unwrap().motd;
        assert_eq!(motd.len(), motd::LINES_KEPT);

        let huge = format!("{PNG_DATA_URL}{}", "A".repeat(MAX_ICON_BASE64 + 1));
        let fits = format!("{PNG_DATA_URL}{}", "A".repeat(MAX_ICON_BASE64));
        let long_name = "x".repeat(MAX_NAME_CHARS + 1);
        let longest_name = "x".repeat(MAX_NAME_CHARS);
        let id = "069a79f444e94726a5befca90e38aaf5";
        let json = serde_json::json!({
            "favicon": huge,
            "players": { "sample": [{ "name": long_name, "id": id }, { "name": longest_name, "id": id }] },
        })
        .to_string();
        let status = parse(&json).unwrap();
        assert_eq!(status.favicon, None);
        assert_eq!(status.sample.len(), 1);
        assert_eq!(status.sample[0].name, longest_name);
        let json = serde_json::json!({ "favicon": fits }).to_string();
        assert_eq!(parse(&json).unwrap().favicon, Some(fits));
    }

    #[test]
    fn varints_are_written_and_read_as_the_game_does() {
        for (value, bytes) in [
            (0, vec![0x00]),
            (1, vec![0x01]),
            (127, vec![0x7f]),
            (128, vec![0x80, 0x01]),
            (255, vec![0xff, 0x01]),
            (25565, vec![0xdd, 0xc7, 0x01]),
            (2147483647, vec![0xff, 0xff, 0xff, 0xff, 0x07]),
            (-1, vec![0xff, 0xff, 0xff, 0xff, 0x0f]),
        ] {
            let mut written = Vec::new();
            write_varint(&mut written, value);
            assert_eq!(written, bytes, "{value}");
            let mut rest = bytes.as_slice();
            assert_eq!(read_varint(&mut rest).unwrap(), value);
            assert!(rest.is_empty());
        }
        let mut too_long = [0xffu8; 6].as_slice();
        assert!(read_varint(&mut too_long).is_err());
    }
}
