use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use launcher_api::{
    ApiClient, ApiError, AppContent, Build, ContentCategory, ContentFile, ContentFileBatch,
    ContentFiles, ContentFingerprints, ContentKind, ContentPage, ContentProjectDetails,
    ContentProjects, ContentQuery, ContentSearch, ContentTarget,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

use crate::curseforge::Curseforge;

pub(crate) const MODRINTH_SEARCH: &str = r#"{"hits":[{"project_id":"AANobbMI","project_type":"mod","slug":"sodium","author":"jellysquid3","title":"Sodium","description":"A high-performance rendering engine replacement for Minecraft.","categories":["neoforge","optimization"],"downloads":238232231,"icon_url":"https://cdn.modrinth.com/data/AANobbMI/icon_96.webp"}],"offset":0,"limit":20,"total_hits":1}"#;
pub(crate) const MODRINTH_VERSION: &str = r#"{"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"uMOpc5uV","project_id":"AANobbMI","name":"Sodium 0.8.13 for NeoForge 1.21.1","version_number":"mc1.21.1-0.8.13-neoforge","changelog":"Fixes.","date_published":"2026-08-28T20:55:02.593669Z","downloads":984336,"version_type":"release","files":[{"hashes":{"sha512":"4f53","sha1":"1757289be21ed18db5b0d90703fa3db1b2de5693"},"url":"https://cdn.modrinth.com/data/AANobbMI/versions/uMOpc5uV/sodium-neoforge-0.8.13%2Bmc1.21.1.jar","filename":"sodium-neoforge-0.8.13+mc1.21.1.jar","primary":true,"size":1292934}],"dependencies":[]}"#;
pub(crate) const APP_SEARCH: &str = r#"{"success":true,"data":{"projects":[{"source":"curseforge","id":"394468","slug":"sodium","kind":"mod","name":"Sodium","summary":"A high-performance rendering engine replacement for Minecraft.","author":"jellysquid3","iconUrl":"https://media.forgecdn.net/avatars/thumbnails/284/773/64/64/sodium.png","url":"https://www.curseforge.com/minecraft/mc-mods/sodium","downloads":14000000}],"pagination":{"page":0,"limit":20,"total":1,"totalPages":1}}}"#;
pub(crate) const APP_FILE: &str = r#"{"success":true,"data":{"file":{"source":"curseforge","projectId":"394468","id":"7064120","fileName":"sodium-neoforge-0.8.13+mc1.21.1.jar","size":1292934,"sha1":"1757289be21ed18db5b0d90703fa3db1b2de5693","pageUrl":"https://www.curseforge.com/minecraft/mc-mods/sodium/files/7064120","download":{"servedBy":"curseforge","url":"https://edge.forgecdn.net/files/7064/120/sodium-neoforge-0.8.13+mc1.21.1.jar"},"displayName":"Sodium 0.8.13 for NeoForge 1.21.1","releaseType":"release","publishedAt":"2026-08-28T20:55:02.593Z","gameVersions":["1.21.1"],"loaders":["neoforge"],"dependencies":[]}}}"#;

const APP_TOKEN: &str = "app-token";

/// The main app asked with one token, as the signed-in player would.
pub(crate) struct SignedIn(ApiClient);

impl AppContent for SignedIn {
    async fn search_content(&self, query: &ContentQuery) -> Result<ContentSearch, ApiError> {
        self.0.search_content(APP_TOKEN, query).await
    }

    async fn content_projects(&self, project_ids: &[u64]) -> Result<ContentProjects, ApiError> {
        self.0.content_projects(APP_TOKEN, project_ids).await
    }

    async fn content_files(
        &self,
        project_id: u64,
        target: &ContentTarget,
        page: ContentPage,
    ) -> Result<ContentFiles, ApiError> {
        self.0
            .content_files(APP_TOKEN, project_id, target, page)
            .await
    }

    async fn content_file(&self, file_id: u64) -> Result<ContentFile, ApiError> {
        self.0.content_file(APP_TOKEN, file_id).await
    }

    async fn content_files_by_id(&self, file_ids: &[u64]) -> Result<ContentFileBatch, ApiError> {
        self.0.content_files_by_id(APP_TOKEN, file_ids).await
    }

    async fn content_project(&self, project_id: u64) -> Result<ContentProjectDetails, ApiError> {
        self.0.content_project(APP_TOKEN, project_id).await
    }

    async fn content_changelog(
        &self,
        project_id: u64,
        file_id: u64,
    ) -> Result<Option<String>, ApiError> {
        self.0
            .content_changelog(APP_TOKEN, project_id, file_id)
            .await
    }

    async fn identify_fingerprints(
        &self,
        fingerprints: &[u32],
    ) -> Result<ContentFingerprints, ApiError> {
        self.0.identify_fingerprints(APP_TOKEN, fingerprints).await
    }

    async fn content_categories(
        &self,
        kind: &ContentKind,
    ) -> Result<Vec<ContentCategory>, ApiError> {
        self.0.content_categories(APP_TOKEN, kind).await
    }
}

/// CurseForge asked through a fake main app at `site`, as the signed-in player.
pub(crate) fn through_the_app(site: &Site) -> Curseforge<SignedIn> {
    let build = Build {
        version: "0.2.0".into(),
        platform: "windows-x86_64".into(),
    };
    Curseforge::new(SignedIn(ApiClient::new(
        reqwest::Client::new(),
        &site.url(),
        &build,
    )))
}

#[derive(Clone)]
struct Answer {
    status: u16,
    headers: String,
    body: String,
}

#[derive(Default)]
struct State {
    answers: HashMap<String, Answer>,
    once: HashMap<String, VecDeque<Answer>>,
    requests: Vec<String>,
}

impl State {
    fn answer(&mut self, target: &str) -> Answer {
        if let Some(answer) = self.once.get_mut(target).and_then(VecDeque::pop_front) {
            return answer;
        }
        let path = target.split('?').next().unwrap_or(target);
        self.answers
            .get(target)
            .or_else(|| self.answers.get(path))
            .cloned()
            .unwrap_or(Answer {
                status: 404,
                headers: String::new(),
                body: String::new(),
            })
    }
}

/// A site that answers by path: the exact `path?query` first, then the path alone. Every request head is kept.
pub(crate) struct Site {
    address: SocketAddr,
    state: Arc<Mutex<State>>,
}

impl Site {
    pub(crate) async fn open() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let site = Self {
            address: listener.local_addr().unwrap(),
            state: Arc::default(),
        };
        let state = site.state.clone();
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let state = state.clone();
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    let mut chunk = [0u8; 1024];
                    while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                        let read = stream.read(&mut chunk).await.unwrap_or(0);
                        if read == 0 {
                            return;
                        }
                        request.extend_from_slice(&chunk[..read]);
                    }
                    let head = String::from_utf8_lossy(&request).into_owned();
                    let target = head.split(' ').nth(1).unwrap_or_default().to_owned();
                    let answer = {
                        let mut state = state.lock().unwrap();
                        state.requests.push(head.clone());
                        state.answer(&target)
                    };
                    let response = format!(
                        "HTTP/1.1 {} Answer\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n{}",
                        answer.status,
                        answer.body.len(),
                        answer.headers,
                        answer.body
                    );
                    let _ = stream.write_all(response.as_bytes()).await;
                });
            }
        });
        site
    }

    pub(crate) fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// Answers `target` with 200 and `body` from now on.
    pub(crate) fn page(&self, target: &str, body: &str) {
        self.answer(target, 200, "", body);
    }

    /// Answers `target` with `status`, the extra `headers` (each ending in CRLF) and `body` from now on.
    pub(crate) fn answer(&self, target: &str, status: u16, headers: &str, body: &str) {
        let answer = Answer {
            status,
            headers: headers.to_owned(),
            body: body.to_owned(),
        };
        self.state
            .lock()
            .unwrap()
            .answers
            .insert(target.to_owned(), answer);
    }

    /// Answers the next request for exactly `target` this way, before whatever `page` or `answer` set.
    pub(crate) fn once(&self, target: &str, status: u16, headers: &str, body: &str) {
        let answer = Answer {
            status,
            headers: headers.to_owned(),
            body: body.to_owned(),
        };
        self.state
            .lock()
            .unwrap()
            .once
            .entry(target.to_owned())
            .or_default()
            .push_back(answer);
    }

    /// The heads of every request so far.
    pub(crate) fn requests(&self) -> Vec<String> {
        self.state.lock().unwrap().requests.clone()
    }

    /// The request lines so far, with the query decoded, like `GET /search?facets=[["project_type:mod"]]`.
    pub(crate) fn targets(&self) -> Vec<String> {
        self.requests()
            .iter()
            .map(|head| {
                let mut words = head.split(' ');
                let method = words.next().unwrap_or_default();
                let target = words.next().unwrap_or_default();
                format!("{method} {}", decoded(target))
            })
            .collect()
    }
}

fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => out.push(b' '),
            b'%' if index + 2 < bytes.len() => {
                let hex = &text[index + 1..index + 3];
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        index += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            byte => out.push(byte),
        }
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_is_decoded_for_reading() {
        assert_eq!(
            decoded("/search?facets=%5B%5B%22a%3Ab%22%5D%5D&query=a+b%26c"),
            r#"/search?facets=[["a:b"]]&query=a b&c"#
        );
        assert_eq!(decoded("/x%"), "/x%");
        assert_eq!(decoded("/x%4"), "/x%4");
    }
}
