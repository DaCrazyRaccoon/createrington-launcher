use std::{io, path::Path, time::Duration};

use launcher_core::link::is_web_link;
use serde::{Deserialize, Serialize};

const UPLOAD_URL: &str = "https://api.mclo.gs/1/log";
const SOURCE: &str = "Createrington Launcher";
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_LINES: usize = 25_000;
const MAX_BYTES: usize = 10_000_000;
const HEAD_LINES: usize = 2_000;
const MASK: &str = "********";
const USER_FOLDERS: [&str; 2] = ["users", "home"];
const TOKEN_START: &str = "eyJ";
const TOKEN_MIN_LENGTH: usize = 40;

/// Why a game log could not be shared. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum ShareError {
    #[error("There is no game log yet. Start the game once first.")]
    NoLog,
    #[error("Could not read the game log.")]
    Read(#[source] io::Error),
    #[error("Could not reach the log service. Check your connection and try again.")]
    Network(#[source] reqwest::Error),
    #[error("The log service did not take the log. Try again in a moment.")]
    Refused,
}

impl ShareError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::NoLog => "no-log",
            Self::Read(_) => "log-read",
            Self::Network(_) => "share-network",
            Self::Refused => "share-refused",
        }
    }
}

#[derive(Serialize)]
struct Upload<'a> {
    content: &'a str,
    source: &'a str,
}

#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    url: Option<String>,
}

/// Uploads a game log to mclo.gs, where anyone with the address can read it.
pub struct LogShare {
    client: reqwest::Client,
    upload_url: String,
}

impl LogShare {
    pub fn new() -> Result<Self, reqwest::Error> {
        Self::at(UPLOAD_URL)
    }

    fn at(upload_url: &str) -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .user_agent(concat!("CreateringtonLauncher/", env!("CARGO_PKG_VERSION")))
            .timeout(UPLOAD_TIMEOUT)
            .build()?;
        Ok(Self {
            client,
            upload_url: upload_url.to_owned(),
        })
    }

    /// Uploads the log and answers with the address it can be read at. Access tokens and the user name in folder paths are masked before anything leaves the machine, and a log over the service's limits keeps its start and its end.
    pub async fn share(&self, log: &Path) -> Result<String, ShareError> {
        let content = prepared(log).await?;
        let upload = Upload {
            content: &content,
            source: SOURCE,
        };
        let response = self
            .client
            .post(&self.upload_url)
            .json(&upload)
            .send()
            .await
            .map_err(ShareError::Network)?;
        let status = response.status();
        if !status.is_success() {
            log::warn!("the log service answered with {status}");
            return Err(ShareError::Refused);
        }
        let answer: Answer = response.json().await.map_err(|error| {
            log::warn!(
                "the log service answered in a form this launcher does not understand: {error}"
            );
            ShareError::Refused
        })?;
        match answer.url {
            Some(url) if answer.success && is_web_link(&url) => {
                log::info!("shared the game log as {url}");
                Ok(url)
            }
            _ => {
                log::warn!("the log service did not answer with the address of the log");
                Err(ShareError::Refused)
            }
        }
    }
}

async fn prepared(log: &Path) -> Result<String, ShareError> {
    let log = log.to_owned();
    let prepare = move || {
        let bytes = match std::fs::read(&log) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(ShareError::NoLog),
            Err(error) => return Err(ShareError::Read(error)),
        };
        if bytes.is_empty() {
            return Err(ShareError::NoLog);
        }
        Ok(trimmed(&scrubbed(&String::from_utf8_lossy(&bytes))))
    };
    tokio::task::spawn_blocking(prepare)
        .await
        .map_err(|error| ShareError::Read(io::Error::other(error)))?
}

fn scrubbed(text: &str) -> String {
    text.split_inclusive('\n')
        .map(|line| {
            let line = without_user_folders(line);
            let line = masked_after(&line, "--accesstoken", " ,=:", " ,]\r\n");
            let line = masked_after(&line, "session id is token:", "", " )\r\n");
            let line = masked_after(&line, "username=", "", " \t\r\n");
            without_tokens(&line)
        })
        .collect()
}

fn is_separator(c: char) -> bool {
    matches!(c, '\\' | '/')
}

fn without_user_folders(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    let mut scrubbed = String::with_capacity(line.len());
    let mut copied = 0;
    let mut at = 0;
    while at < line.len() {
        let found = USER_FOLDERS
            .iter()
            .find(|folder| lower[at..].starts_with(**folder))
            .filter(|_| line[..at].ends_with(is_separator));
        let Some(folder) = found else {
            at += lower[at..].chars().next().map_or(1, char::len_utf8);
            continue;
        };
        let after = at + folder.len();
        let separators = line[after..]
            .find(|c| !is_separator(c))
            .unwrap_or(line.len() - after);
        let name_start = after + separators;
        let name_length = line[name_start..]
            .find(|c| is_separator(c) || "\"',;)]\r\n".contains(c))
            .unwrap_or(line.len() - name_start);
        if separators == 0 || name_length == 0 {
            at = after;
            continue;
        }
        scrubbed.push_str(&line[copied..name_start]);
        scrubbed.push_str(MASK);
        copied = name_start + name_length;
        at = copied;
    }
    scrubbed.push_str(&line[copied..]);
    scrubbed
}

fn masked_after(line: &str, marker: &str, skipped: &str, ends: &str) -> String {
    let lower = line.to_ascii_lowercase();
    let mut masked = String::with_capacity(line.len());
    let mut copied = 0;
    let mut from = 0;
    while let Some(found) = lower[from..].find(marker) {
        let after = from + found + marker.len();
        let start = line[after..]
            .find(|c| !skipped.contains(c))
            .map_or(line.len(), |skip| after + skip);
        let length = line[start..]
            .find(|c| ends.contains(c))
            .unwrap_or(line.len() - start);
        if length > 0 {
            masked.push_str(&line[copied..start]);
            masked.push_str(MASK);
            copied = start + length;
        }
        from = start + length;
    }
    masked.push_str(&line[copied..]);
    masked
}

fn is_token_character(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')
}

fn without_tokens(line: &str) -> String {
    let mut scrubbed = String::with_capacity(line.len());
    let mut copied = 0;
    let mut from = 0;
    while let Some(found) = line[from..].find(TOKEN_START) {
        let start = from + found;
        let length = line[start..]
            .find(|c| !is_token_character(c))
            .unwrap_or(line.len() - start);
        let token = &line[start..start + length];
        let stands_alone = !line[..start].ends_with(is_token_character);
        if stands_alone && length >= TOKEN_MIN_LENGTH && token.matches('.').count() >= 2 {
            scrubbed.push_str(&line[copied..start]);
            scrubbed.push_str(MASK);
            copied = start + length;
        }
        from = start + length.max(TOKEN_START.len());
    }
    scrubbed.push_str(&line[copied..]);
    scrubbed
}

fn trimmed(text: &str) -> String {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    if lines.len() <= MAX_LINES && text.len() <= MAX_BYTES {
        return text.to_owned();
    }
    let size = |lines: &[&str]| lines.iter().map(|line| line.len()).sum::<usize>();
    let mut head = HEAD_LINES.min(lines.len());
    if size(&lines[..head]) > MAX_BYTES / 4 {
        head = 0;
    }
    let note =
        |left_out: usize| format!("[{SOURCE}] {left_out} lines of the log are left out here\n");
    let room = MAX_BYTES - size(&lines[..head]) - note(lines.len()).len();
    let mut tail = lines.len().saturating_sub(MAX_LINES - head - 1).max(head);
    let mut tail_size = size(&lines[tail..]);
    while tail < lines.len() && tail_size > room {
        tail_size -= lines[tail].len();
        tail += 1;
    }
    let mut kept = String::with_capacity(MAX_BYTES);
    kept.extend(lines[..head].iter().copied());
    kept.push_str(&note(tail - head));
    kept.extend(lines[tail..].iter().copied());
    if tail == lines.len() {
        let last = lines.last().copied().unwrap_or_default();
        let mut cut = last.len().saturating_sub(room);
        while !last.is_char_boundary(cut) {
            cut += 1;
        }
        kept.push_str(&last[cut..]);
    }
    kept
}

#[cfg(test)]
mod tests {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        task::JoinHandle,
    };

    use super::*;
    use crate::testing::scratch_dir;

    const TOKEN: &str = "eyJraWQiOiJhYzg0YSIsImFsZyI6IkhTMjU2In0.eyJ4dWlkIjoiMjUzNTQyMzQ1Njc4OTAxMiJ9.c2lnbmF0dXJl-_x";

    #[test]
    fn user_name_is_masked_in_every_form_of_a_folder_path() {
        let scrub = |line: &str| scrubbed(line);
        assert_eq!(
            scrub(
                r"--gameDir, C:\Users\matej\AppData\Local\com.createrington.launcher\instances\dev,"
            ),
            r"--gameDir, C:\Users\********\AppData\Local\com.createrington.launcher\instances\dev,"
        );
        assert_eq!(
            scrub(r#"{"path":"C:\\Users\\John Doe\\AppData\\x.jar"}"#),
            r#"{"path":"C:\\Users\\********\\AppData\\x.jar"}"#
        );
        assert_eq!(
            scrub("file:///C:/Users/matej/AppData/x.jar and c:/users/MATEJ~1/y"),
            "file:///C:/Users/********/AppData/x.jar and c:/users/********/y"
        );
        assert_eq!(
            scrub("user.home=C:\\Users\\matej\nnext line"),
            "user.home=C:\\Users\\********\nnext line"
        );
        assert_eq!(
            scrub("/home/matej/.local and /Users/matej/Library"),
            "/home/********/.local and /Users/********/Library"
        );
        assert_eq!(
            scrub("USERNAME=matej USERDOMAIN=PC"),
            "USERNAME=******** USERDOMAIN=PC"
        );
    }

    #[test]
    fn text_that_only_looks_like_a_user_folder_stays() {
        for line in [
            "12 users online, homes are set",
            "Loading net.minecraft.users.Cache",
            r"C:\Users\",
            "homework/users",
            "[Render thread/INFO]: Stopping!",
            "žluťoučký kůň \\Usersž",
        ] {
            assert_eq!(scrubbed(line), line, "{line}");
        }
    }

    #[test]
    fn access_token_is_masked_wherever_the_game_prints_it() {
        let scrub = |line: &str| scrubbed(line);
        assert_eq!(
            scrub(&format!(
                "args [--username, matej, --accessToken, {TOKEN}, --clientId, x]"
            )),
            "args [--username, matej, --accessToken, ********, --clientId, x]"
        );
        assert_eq!(
            scrub("java --accessToken secret-token --userType msa"),
            "java --accessToken ******** --userType msa"
        );
        assert_eq!(
            scrub("(Session ID is token:secret-token:069a79f444e94726a5befca90e38aaf5)"),
            "(Session ID is token:********)"
        );
        assert_eq!(
            scrub(&format!(
                "Authorization: Bearer {TOKEN}\n\"token\":\"{TOKEN}\""
            )),
            "Authorization: Bearer ********\n\"token\":\"********\""
        );
        assert_eq!(
            scrub("--accessToken, ❄❄❄❄❄❄❄❄, --clientId"),
            "--accessToken, ********, --clientId"
        );
        for line in [
            "eyJ is how a token starts",
            "keyJoint.model.json loaded",
            "eyJhbGciOiJIUzI1NiJ9.short",
            "--accessToken",
        ] {
            assert_eq!(scrub(line), line, "{line}");
        }
    }

    #[test]
    fn log_within_the_limits_is_shared_whole() {
        let log = "first\nsecond\nlast without a line end";
        assert_eq!(trimmed(log), log);
        assert_eq!(trimmed(""), "");
    }

    #[test]
    fn log_with_too_many_lines_keeps_its_start_and_its_end() {
        let log: String = (0..40_000).map(|line| format!("line {line}\n")).collect();

        let kept = trimmed(&log);

        let lines: Vec<&str> = kept.lines().collect();
        assert_eq!(lines.len(), MAX_LINES);
        assert_eq!(lines[0], "line 0");
        assert_eq!(lines[HEAD_LINES - 1], "line 1999");
        assert_eq!(
            lines[HEAD_LINES],
            "[Createrington Launcher] 15001 lines of the log are left out here"
        );
        assert_eq!(lines[HEAD_LINES + 1], "line 17001");
        assert_eq!(lines[MAX_LINES - 1], "line 39999");
    }

    #[test]
    fn log_with_too_many_bytes_keeps_as_much_of_its_end_as_fits() {
        let long = "x".repeat(999);
        let log: String = (0..12_000)
            .map(|line| format!("{line:05} {long}\n"))
            .collect();
        assert!(log.len() > MAX_BYTES);

        let kept = trimmed(&log);

        assert!(kept.len() <= MAX_BYTES);
        assert!(kept.len() > MAX_BYTES - 2_000);
        assert!(kept.starts_with("00000 "));
        assert!(kept.contains("lines of the log are left out here\n"));
        assert!(kept.ends_with(&format!("11999 {long}\n")));

        let one_line = "é".repeat(MAX_BYTES);
        let kept = trimmed(&one_line);
        assert!(kept.len() <= MAX_BYTES);
        assert!(kept.ends_with("ééé"));
    }

    async fn serve(status: u16, body: &'static str) -> (LogShare, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let request = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let read = stream.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..read]);
                let text = String::from_utf8_lossy(&request);
                let Some((head, sent)) = text.split_once("\r\n\r\n") else {
                    continue;
                };
                let length: usize = head
                    .lines()
                    .find_map(|line| {
                        let line = line.to_ascii_lowercase();
                        line.strip_prefix("content-length: ")?.parse().ok()
                    })
                    .unwrap_or(0);
                if sent.len() >= length {
                    break;
                }
            }
            let response = format!(
                "HTTP/1.1 {status} Answer\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).await.unwrap();
            String::from_utf8_lossy(&request).into_owned()
        });
        let share = LogShare::at(&format!("http://{address}/1/log")).unwrap();
        (share, request)
    }

    #[tokio::test]
    async fn shared_log_leaves_without_the_token_and_the_user_name() {
        let dir = scratch_dir("share-ok");
        let log = dir.join("game.log");
        let lines = format!(
            "Starting Minecraft for matej\nargs [--gameDir, C:\\Users\\matej\\AppData, --accessToken, {TOKEN}]\nStopping!\n"
        );
        std::fs::write(&log, lines).unwrap();
        let (share, request) = serve(
            200,
            r#"{"success":true,"id":"HpAwPry","url":"https://mclo.gs/HpAwPry"}"#,
        )
        .await;

        let url = share.share(&log).await.unwrap();

        assert_eq!(url, "https://mclo.gs/HpAwPry");
        let request = request.await.unwrap();
        assert!(request.starts_with("POST /1/log HTTP/1.1"));
        let body: serde_json::Value =
            serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(body["source"], "Createrington Launcher");
        assert_eq!(
            body["content"],
            "Starting Minecraft for matej\nargs [--gameDir, C:\\Users\\********\\AppData, --accessToken, ********]\nStopping!\n"
        );
        assert!(!request.contains(TOKEN));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn answer_that_is_no_address_of_a_log_counts_as_refused() {
        let dir = scratch_dir("share-refused");
        let log = dir.join("game.log");
        std::fs::write(&log, "a log\n").unwrap();

        for (status, body) in [
            (
                200,
                r#"{"success":false,"error":"Required POST argument 'content' is empty."}"#,
            ),
            (200, r#"{"success":true,"url":"javascript:alert(1)"}"#),
            (200, r#"{"success":true}"#),
            (200, "not json"),
            (429, r#"{"success":false,"error":"rate limit"}"#),
            (500, ""),
        ] {
            let (share, _request) = serve(status, body).await;
            let refused = share.share(&log).await;
            assert!(
                matches!(refused, Err(ShareError::Refused)),
                "{status} {body}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn log_that_is_not_there_is_not_uploaded() {
        let dir = scratch_dir("share-none");
        let share = LogShare::at("http://127.0.0.1:9/1/log").unwrap();

        let missing = share.share(&dir.join("game.log")).await;
        assert!(matches!(missing, Err(ShareError::NoLog)));
        assert_eq!(ShareError::NoLog.kind(), "no-log");

        std::fs::write(dir.join("game.log"), "").unwrap();
        let empty = share.share(&dir.join("game.log")).await;
        assert!(matches!(empty, Err(ShareError::NoLog)));

        std::fs::write(dir.join("game.log"), "a log\n").unwrap();
        let unreachable = share.share(&dir.join("game.log")).await;
        assert!(matches!(unreachable, Err(ShareError::Network(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
