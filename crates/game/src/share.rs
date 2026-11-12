use std::{
    cmp::Reverse,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
    time::Duration,
};

use launcher_core::link::is_web_link;
use serde::{Deserialize, Serialize};

use crate::error::GameFailureKind;

const UPLOAD_URL: &str = "https://api.mclo.gs/1/log";
const LOG_URL_START: &str = "https://mclo.gs/";
const SOURCE: &str = "Createrington Launcher";
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_LINES: usize = 25_000;
const MAX_BYTES: usize = 10_000_000;
const HEAD_LINES: usize = 2_000;
const HEAD_BYTES: usize = MAX_BYTES / 4;
const WHOLE_READ_BYTES: u64 = 2 * MAX_BYTES as u64;
const NAME_MIN_CHARS: usize = 3;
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
    pub fn kind(&self) -> GameFailureKind {
        match self {
            Self::NoLog => GameFailureKind::NoLog,
            Self::Read(_) => GameFailureKind::LogRead,
            Self::Network(_) => GameFailureKind::ShareNetwork,
            Self::Refused => GameFailureKind::ShareRefused,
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
    user_names: Vec<String>,
}

impl LogShare {
    pub fn new() -> Result<Self, reqwest::Error> {
        Self::at(UPLOAD_URL, user_names())
    }

    pub(crate) fn at(upload_url: &str, user_names: Vec<String>) -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .user_agent(concat!("CreateringtonLauncher/", env!("CARGO_PKG_VERSION")))
            .timeout(UPLOAD_TIMEOUT)
            .build()?;
        Ok(Self {
            client,
            upload_url: upload_url.to_owned(),
            user_names,
        })
    }

    /// Uploads the log and answers with the address it can be read at. Access tokens, the name of the system's user and the name in folder paths are masked before anything leaves the machine, and a log over the service's limits keeps its start and its end.
    pub async fn share(&self, log: &Path) -> Result<String, ShareError> {
        let content = prepared(log, self.user_names.clone()).await?;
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
            Some(url) if answer.success && url.starts_with(LOG_URL_START) && is_web_link(&url) => {
                log::info!("shared the game log as {url}");
                Ok(url)
            }
            _ => {
                log::warn!("the log service did not answer with the address of the log");
                Err(ShareError::Refused)
            }
        }
    }

    /// The text with access tokens, the name of the system's user and the name in folder paths masked, as a shared log has them.
    pub fn masked(&self, text: &str) -> String {
        scrubbed(text, &self.user_names)
    }
}

fn user_names() -> Vec<String> {
    let named = |variable: &str| std::env::var(variable).ok();
    let folder = |variable: &str| {
        let home = std::env::var_os(variable)?;
        let name = Path::new(&home).file_name()?;
        Some(name.to_string_lossy().into_owned())
    };
    let names = [
        named("USERNAME"),
        named("USER"),
        folder("USERPROFILE"),
        folder("HOME"),
    ];
    let mut names: Vec<String> = names
        .into_iter()
        .flatten()
        .map(|name| name.to_ascii_lowercase())
        .filter(|name| name.chars().count() >= NAME_MIN_CHARS)
        .collect();
    names.sort_by_key(|name| (Reverse(name.len()), name.clone()));
    names.dedup();
    names
}

struct Excerpt {
    start: Vec<u8>,
    end: Option<Vec<u8>>,
}

fn excerpt(log: &Path) -> io::Result<Excerpt> {
    let mut file = File::open(log)?;
    let mut start = Vec::new();
    if file.metadata()?.len() <= WHOLE_READ_BYTES {
        file.take(WHOLE_READ_BYTES).read_to_end(&mut start)?;
        return Ok(Excerpt { start, end: None });
    }
    (&file).take(HEAD_BYTES as u64).read_to_end(&mut start)?;
    let whole_lines = start.iter().rposition(|byte| *byte == b'\n');
    start.truncate(whole_lines.map_or(0, |at| at + 1));
    let mut end = Vec::new();
    file.seek(SeekFrom::End(-(MAX_BYTES as i64)))?;
    file.take(MAX_BYTES as u64).read_to_end(&mut end)?;
    if let Some(cut_line) = end.iter().position(|byte| *byte == b'\n') {
        end.drain(..=cut_line);
    }
    Ok(Excerpt {
        start,
        end: Some(end),
    })
}

async fn prepared(log: &Path, user_names: Vec<String>) -> Result<String, ShareError> {
    let log = log.to_owned();
    let prepare = move || {
        let excerpt = match excerpt(&log) {
            Ok(excerpt) => excerpt,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(ShareError::NoLog),
            Err(error) => return Err(ShareError::Read(error)),
        };
        if excerpt.start.is_empty() && excerpt.end.is_none() {
            return Err(ShareError::NoLog);
        }
        let scrub = |bytes: &[u8]| scrubbed(&String::from_utf8_lossy(bytes), &user_names);
        let start = scrub(&excerpt.start);
        let end = excerpt.end.as_deref().map(scrub);
        let mut lines: Vec<&str> = start.split_inclusive('\n').collect();
        let seam = end.as_ref().map(|_| lines.len());
        if let Some(end) = &end {
            lines.extend(end.split_inclusive('\n'));
        }
        Ok(trimmed(&lines, seam))
    };
    tokio::task::spawn_blocking(prepare)
        .await
        .map_err(|error| ShareError::Read(io::Error::other(error)))?
}

fn scrubbed(text: &str, user_names: &[String]) -> String {
    text.split_inclusive('\n')
        .map(|line| {
            let line = without_names(line, user_names);
            let line = without_user_folders(&line);
            let line = masked_after(&line, "--accesstoken", " ,=:", " ,]\r\n");
            let line = masked_after(&line, "session id is token:", "", " )\r\n");
            let line = masked_after(&line, "username=", "", " \t\r\n");
            without_tokens(&line)
        })
        .collect()
}

fn without_names(line: &str, names: &[String]) -> String {
    let mut line = line.to_owned();
    for name in names {
        let lower = line.to_ascii_lowercase();
        if !lower.contains(name.as_str()) {
            continue;
        }
        let mut masked = String::with_capacity(line.len());
        let mut copied = 0;
        let mut from = 0;
        while let Some(found) = lower[from..].find(name.as_str()) {
            let start = from + found;
            let end = start + name.len();
            let stands_alone = !line[..start].ends_with(char::is_alphanumeric)
                && !line[end..].starts_with(char::is_alphanumeric);
            if stands_alone {
                masked.push_str(&line[copied..start]);
                masked.push_str(MASK);
                copied = end;
            }
            from = end;
        }
        masked.push_str(&line[copied..]);
        line = masked;
    }
    line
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

fn trimmed(lines: &[&str], seam: Option<usize>) -> String {
    let size = |lines: &[&str]| lines.iter().map(|line| line.len()).sum::<usize>();
    if seam.is_none() && lines.len() <= MAX_LINES && size(lines) <= MAX_BYTES {
        return lines.concat();
    }
    let head_limit = HEAD_LINES.min(seam.unwrap_or(lines.len()));
    let mut head = 0;
    let mut head_size = 0;
    while head < head_limit && head_size + lines[head].len() <= HEAD_BYTES {
        head_size += lines[head].len();
        head += 1;
    }
    let note = |left_out: usize| match seam {
        Some(_) => format!("[{SOURCE}] the middle of the log is left out here\n"),
        None => format!("[{SOURCE}] {left_out} lines of the log are left out here\n"),
    };
    let room = MAX_BYTES - head_size - note(lines.len()).len();
    let first_after_head = seam.unwrap_or(head).max(head);
    let mut tail = lines
        .len()
        .saturating_sub(MAX_LINES - head - 1)
        .max(first_after_head);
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

    fn trim(text: &str) -> String {
        let lines: Vec<&str> = text.split_inclusive('\n').collect();
        trimmed(&lines, None)
    }

    #[test]
    fn user_name_is_masked_in_every_form_of_a_folder_path() {
        let scrub = |line: &str| scrubbed(line, &[]);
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
            assert_eq!(scrubbed(line, &[]), line, "{line}");
        }
    }

    #[test]
    fn name_of_the_systems_user_is_masked_wherever_it_stands_alone() {
        let names = ["d'angelo".to_owned(), "smith, john".to_owned()];
        let scrub = |line: &str| scrubbed(line, &names);
        assert_eq!(
            scrub(r"C:\Users\D'Angelo\AppData and C:\Users\Smith, John\AppData"),
            r"C:\Users\********\AppData and C:\Users\********\AppData"
        );
        assert_eq!(
            scrub("user.name=D'Angelo, LOGNAME=d'angelo (D'ANGELO)"),
            "user.name=********, LOGNAME=******** (********)"
        );
        assert_eq!(
            scrub("D'Angelos and McD'Angelo stay"),
            "D'Angelos and McD'Angelo stay"
        );

        let names = user_names();
        assert!(names
            .iter()
            .all(|name| name.chars().count() >= NAME_MIN_CHARS));
        assert!(names.iter().all(|name| *name == name.to_ascii_lowercase()));
    }

    #[test]
    fn access_token_is_masked_wherever_the_game_prints_it() {
        let scrub = |line: &str| scrubbed(line, &[]);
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
        assert_eq!(trim(log), log);
        assert_eq!(trim(""), "");
    }

    #[test]
    fn log_with_too_many_lines_keeps_its_start_and_its_end() {
        let log: String = (0..40_000).map(|line| format!("line {line}\n")).collect();

        let kept = trim(&log);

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

        let kept = trim(&log);

        assert!(kept.len() <= MAX_BYTES);
        assert!(kept.len() > MAX_BYTES - 2_000);
        assert!(kept.starts_with("00000 "));
        assert!(kept.contains("lines of the log are left out here\n"));
        assert!(kept.ends_with(&format!("11999 {long}\n")));

        let one_line = "é".repeat(MAX_BYTES);
        let kept = trim(&one_line);
        assert!(kept.len() <= MAX_BYTES);
        assert!(kept.ends_with("ééé"));
    }

    #[tokio::test]
    async fn runaway_log_is_read_only_at_its_start_and_its_end() {
        let dir = scratch_dir("share-runaway");
        let log = dir.join("game.log");
        let filler = "x".repeat(90);
        let lines: String = (0..260_000)
            .map(|line| format!("{line:06} {filler}\n"))
            .collect();
        assert!(lines.len() as u64 > WHOLE_READ_BYTES);
        std::fs::write(&log, &lines).unwrap();

        let kept = prepared(&log, Vec::new()).await.unwrap();

        let lines: Vec<&str> = kept.lines().collect();
        assert_eq!(lines.len(), MAX_LINES);
        assert!(kept.len() <= MAX_BYTES);
        assert!(lines[0].starts_with("000000 "));
        assert!(lines[HEAD_LINES - 1].starts_with("001999 "));
        assert_eq!(
            lines[HEAD_LINES],
            "[Createrington Launcher] the middle of the log is left out here"
        );
        assert!(lines[HEAD_LINES + 1].starts_with("237001 "));
        assert!(lines[MAX_LINES - 1].starts_with("259999 "));
        assert!(lines
            .iter()
            .all(|line| line.len() == 97 || line.starts_with('[')));
        let _ = std::fs::remove_dir_all(&dir);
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
        let upload_url = format!("http://{address}/1/log");
        let share = LogShare::at(&upload_url, vec!["matej".into()]).unwrap();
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
            "Starting Minecraft for ********\nargs [--gameDir, C:\\Users\\********\\AppData, --accessToken, ********]\nStopping!\n"
        );
        assert!(!request.contains(TOKEN));
        assert!(!request.contains("matej"));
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
            (
                200,
                r#"{"success":true,"url":"https://example.com/HpAwPry"}"#,
            ),
            (
                200,
                r#"{"success":true,"url":"https://mclo.gs.example.com/x"}"#,
            ),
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
        let share = LogShare::at("http://127.0.0.1:9/1/log", Vec::new()).unwrap();

        let missing = share.share(&dir.join("game.log")).await;
        assert!(matches!(missing, Err(ShareError::NoLog)));
        assert_eq!(ShareError::NoLog.kind(), GameFailureKind::NoLog);

        std::fs::write(dir.join("game.log"), "").unwrap();
        let empty = share.share(&dir.join("game.log")).await;
        assert!(matches!(empty, Err(ShareError::NoLog)));

        std::fs::write(dir.join("game.log"), "a log\n").unwrap();
        let unreachable = share.share(&dir.join("game.log")).await;
        assert!(matches!(unreachable, Err(ShareError::Network(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
