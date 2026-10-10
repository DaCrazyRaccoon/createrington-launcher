use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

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
