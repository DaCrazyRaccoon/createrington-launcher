use std::{
    collections::{HashMap, HashSet, VecDeque},
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

use crate::LOOK_AGAIN;

/// One request a site was sent.
#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    /// The path with its query, as the request line names it.
    pub target: String,
    /// The request line and the headers, as sent.
    pub head: String,
    /// The body, read as far as `Content-Length` says.
    pub body: Vec<u8>,
}

impl Request {
    /// The target without its query.
    pub(crate) fn path(&self) -> &str {
        self.target.split('?').next().unwrap_or(&self.target)
    }

    /// The value of the header `name`, whatever its case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.head.lines().skip(1).find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim()
                .eq_ignore_ascii_case(name)
                .then_some(value.trim())
        })
    }

    pub fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// Reads one request from `stream`: its head, then as much body as `Content-Length` names. `None` when the connection ends before the head does.
pub async fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut received = Vec::new();
    let mut chunk = [0u8; 4096];
    let end = loop {
        if let Some(at) = received.windows(4).position(|window| window == b"\r\n\r\n") {
            break at;
        }
        let read = stream.read(&mut chunk).await.unwrap_or(0);
        if read == 0 {
            return None;
        }
        received.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&received[..end]).into_owned();
    let mut body = received.split_off(end + 4);
    let mut request = Request {
        method: head.split(' ').next().unwrap_or_default().to_owned(),
        target: head.split(' ').nth(1).unwrap_or_default().to_owned(),
        head,
        body: Vec::new(),
    };
    let length: usize = request
        .header("content-length")
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    while body.len() < length {
        let read = stream.read(&mut chunk).await.unwrap_or(0);
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    request.body = body;
    Some(request)
}

/// The address of a port nobody listens on, so that a request to it fails to connect.
pub fn unreachable_url() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}

/// The address of a server that takes every connection and never answers.
pub async fn silent_url() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((stream, _)) = listener.accept().await {
            held.push(stream);
        }
    });
    format!("http://{address}")
}

#[derive(Clone)]
struct Answer {
    status: u16,
    headers: String,
    body: Vec<u8>,
}

impl Answer {
    fn new(status: u16, headers: &str, body: &[u8]) -> Self {
        Self {
            status,
            headers: headers.to_owned(),
            body: body.to_vec(),
        }
    }

    async fn write_to(&self, stream: &mut TcpStream) {
        let head = format!(
            "HTTP/1.1 {} Answer\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n",
            self.status,
            self.body.len(),
            self.headers
        );
        let _ = stream.write_all(head.as_bytes()).await;
        let _ = stream.write_all(&self.body).await;
    }
}

#[derive(Default)]
struct State {
    pages: HashMap<String, Answer>,
    once: HashMap<String, VecDeque<Answer>>,
    held: HashSet<String>,
    requests: Vec<Request>,
}

impl State {
    fn answer(&mut self, request: &Request) -> Answer {
        let keys = [request.target.as_str(), request.path()];
        for key in keys {
            if let Some(answer) = self.once.get_mut(key).and_then(VecDeque::pop_front) {
                return answer;
            }
        }
        keys.iter()
            .find_map(|key| self.pages.get(*key))
            .cloned()
            .unwrap_or_else(|| Answer::new(404, "", b""))
    }

    fn holds(&self, request: &Request) -> bool {
        self.held.contains(&request.target) || self.held.contains(request.path())
    }
}

/// A web site on a port of its own that answers by target: the exact `path?query` first, then the path alone, and 404 for what it does not know. It keeps every request it was sent.
pub struct Site {
    address: SocketAddr,
    state: Arc<Mutex<State>>,
}

impl Site {
    pub async fn open() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let site = Self {
            address: listener.local_addr().unwrap(),
            state: Arc::default(),
        };
        let state = site.state.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let state = state.clone();
                tokio::spawn(async move {
                    let Some(request) = read_request(&mut stream).await else {
                        return;
                    };
                    state.lock().unwrap().requests.push(request.clone());
                    while state.lock().unwrap().holds(&request) {
                        tokio::time::sleep(LOOK_AGAIN).await;
                    }
                    let answer = state.lock().unwrap().answer(&request);
                    answer.write_to(&mut stream).await;
                });
            }
        });
        site
    }

    /// A site that answers its next requests with `answers` (status, extra headers each ending in `\r\n`, body), one each in their order whatever they ask for, and then closes its port, so that a request after them cannot connect.
    pub async fn in_turn<'a>(answers: impl IntoIterator<Item = (u16, &'a str, &'a str)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let site = Self {
            address: listener.local_addr().unwrap(),
            state: Arc::default(),
        };
        let answers: Vec<_> = answers
            .into_iter()
            .map(|(status, headers, body)| Answer::new(status, headers, body.as_bytes()))
            .collect();
        let state = site.state.clone();
        tokio::spawn(async move {
            for answer in answers {
                let Ok((mut stream, _)) = listener.accept().await else {
                    return;
                };
                if let Some(request) = read_request(&mut stream).await {
                    state.lock().unwrap().requests.push(request);
                }
                answer.write_to(&mut stream).await;
            }
        });
        site
    }

    #[cfg(test)]
    pub(crate) fn address(&self) -> SocketAddr {
        self.address
    }

    /// The full address of `path` on this site; an empty `path` is the site itself.
    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    /// Answers `target` with 200 and `body` from now on.
    pub fn page(&self, target: &str, body: impl AsRef<[u8]>) {
        self.answer(target, 200, "", body);
    }

    /// Answers `target` with `status`, the extra `headers` (each line ending in `\r\n`) and `body` from now on.
    pub fn answer(&self, target: &str, status: u16, headers: &str, body: impl AsRef<[u8]>) {
        let answer = Answer::new(status, headers, body.as_ref());
        let mut state = self.state.lock().unwrap();
        state.pages.insert(target.to_owned(), answer);
    }

    /// Answers the next request for `target` this way, before the page set for it; several go out in the order they were given.
    pub fn once(&self, target: &str, status: u16, headers: &str, body: impl AsRef<[u8]>) {
        let answer = Answer::new(status, headers, body.as_ref());
        let mut state = self.state.lock().unwrap();
        state
            .once
            .entry(target.to_owned())
            .or_default()
            .push_back(answer);
    }

    /// The next `times` requests for `target` are answered with `status`, and with a `Retry-After` of `wait` seconds when it is given.
    pub fn refuse(&self, target: &str, status: u16, times: usize, wait: Option<u64>) {
        let headers = wait
            .map(|seconds| format!("Retry-After: {seconds}\r\n"))
            .unwrap_or_default();
        for _ in 0..times {
            self.once(target, status, &headers, b"");
        }
    }

    /// The body `target` is answered with from now on, empty when it has none.
    pub fn body(&self, target: &str) -> Vec<u8> {
        let state = self.state.lock().unwrap();
        state
            .pages
            .get(target)
            .map(|answer| answer.body.clone())
            .unwrap_or_default()
    }

    /// Forgets the page of `target`, which is answered with 404 from now on.
    pub fn remove(&self, target: &str) {
        self.state.lock().unwrap().pages.remove(target);
    }

    /// A request for `target` gets no answer until `release`.
    pub fn hold(&self, target: &str) {
        self.state.lock().unwrap().held.insert(target.to_owned());
    }

    pub fn release(&self, target: &str) {
        self.state.lock().unwrap().held.remove(target);
    }

    /// Every request so far, in the order they came.
    pub fn requests(&self) -> Vec<Request> {
        self.state.lock().unwrap().requests.clone()
    }

    /// The target of every request so far, in the order they came.
    pub fn targets(&self) -> Vec<String> {
        let state = self.state.lock().unwrap();
        let requests = state.requests.iter();
        requests.map(|request| request.target.clone()).collect()
    }

    /// The request line and headers of every request so far, in order, lowercased.
    pub fn heads(&self) -> Vec<String> {
        let state = self.state.lock().unwrap();
        let requests = state.requests.iter();
        requests
            .map(|request| request.head.to_ascii_lowercase())
            .collect()
    }

    /// How many requests named exactly `target`.
    pub fn asked_for(&self, target: &str) -> usize {
        let state = self.state.lock().unwrap();
        let requests = state.requests.iter();
        requests.filter(|request| request.target == target).count()
    }
}
