use std::time::Duration;

use reqwest::{Client, RequestBuilder, Response};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::error::{ApiError, ErrorBody};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// Talks to the launcher endpoints of the main app.
pub struct ApiClient {
    http: Client,
    base_url: String,
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: T,
}

impl ApiClient {
    pub fn new(http: Client, base_url: &str) -> Self {
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
        }
    }

    pub(crate) async fn post<B, T>(&self, path: &str, body: &B) -> Result<T, ApiError>
    where
        B: Serialize + ?Sized,
        T: DeserializeOwned,
    {
        let response = self.send(path, body).await?;
        Ok(response.json::<Envelope<T>>().await?.data)
    }

    pub(crate) async fn get_as<T>(&self, path: &str, access_token: &str) -> Result<T, ApiError>
    where
        T: DeserializeOwned,
    {
        let request = self
            .http
            .get(format!("{}{path}", self.base_url))
            .timeout(REQUEST_TIMEOUT)
            .bearer_auth(access_token);
        let response = self.answer(path, request).await?;
        Ok(response.json::<Envelope<T>>().await?.data)
    }

    pub(crate) async fn post_as<B, T>(
        &self,
        path: &str,
        access_token: &str,
        body: &B,
        timeout: Duration,
    ) -> Result<T, ApiError>
    where
        B: Serialize + ?Sized,
        T: DeserializeOwned,
    {
        let request = self
            .http
            .post(format!("{}{path}", self.base_url))
            .timeout(timeout)
            .bearer_auth(access_token)
            .json(body);
        let response = self.answer(path, request).await?;
        Ok(response.json::<Envelope<T>>().await?.data)
    }

    pub(crate) async fn send<B>(&self, path: &str, body: &B) -> Result<Response, ApiError>
    where
        B: Serialize + ?Sized,
    {
        let request = self
            .http
            .post(format!("{}{path}", self.base_url))
            .timeout(REQUEST_TIMEOUT)
            .json(body);
        self.answer(path, request).await
    }

    async fn answer(&self, path: &str, request: RequestBuilder) -> Result<Response, ApiError> {
        let response = request.send().await?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }

        let text = response.text().await.unwrap_or_default();
        let (code, message) = match serde_json::from_str::<ErrorBody>(&text) {
            Ok(body) => (body.error.code, body.message),
            Err(_) => (None, String::new()),
        };
        log::warn!("the app answered {path} with {status} ({code:?}): {message}");
        Err(ApiError::Refused {
            status: status.as_u16(),
            code,
            message,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        task::JoinHandle,
    };

    use super::*;

    pub(crate) async fn serve(status: u16, body: &'static str) -> (ApiClient, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let request = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let request = read_request(&mut stream).await;
            let response = format!(
                "HTTP/1.1 {status} Answer\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).await.unwrap();
            request
        });
        let api = ApiClient::new(Client::new(), &format!("http://{address}/"));
        (api, request)
    }

    /// Answers one request per body, in their order, and then no more.
    pub(crate) async fn serve_all(
        bodies: Vec<&'static str>,
    ) -> (ApiClient, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let requests = tokio::spawn(async move {
            let mut requests = Vec::new();
            for body in bodies {
                let (mut stream, _) = listener.accept().await.unwrap();
                requests.push(read_request(&mut stream).await);
                let response = format!(
                    "HTTP/1.1 200 Answer\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(response.as_bytes()).await.unwrap();
            }
            requests
        });
        let api = ApiClient::new(Client::new(), &format!("http://{address}/"));
        (api, requests)
    }

    async fn read_request(stream: &mut tokio::net::TcpStream) -> String {
        let mut request = Vec::new();
        let mut chunk = [0u8; 1024];
        loop {
            let read = stream.read(&mut chunk).await.unwrap();
            request.extend_from_slice(&chunk[..read]);
            let text = String::from_utf8_lossy(&request);
            let Some((head, body)) = text.split_once("\r\n\r\n") else {
                continue;
            };
            let length = head
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length: ")?
                        .parse()
                        .ok()
                })
                .unwrap_or(0);
            if read == 0 || body.len() >= length {
                return text.into_owned();
            }
        }
    }

    #[tokio::test]
    async fn answer_that_is_not_json_is_a_refusal_without_a_code() {
        let (api, _request) = serve(502, "Bad Gateway").await;

        let Err(error) = api.send("/api/launcher/auth/challenge", &[(); 0]).await else {
            panic!("the request must be refused");
        };
        assert!(matches!(
            error,
            ApiError::Refused {
                status: 502,
                code: None,
                ..
            }
        ));
    }

    #[tokio::test]
    async fn success_in_an_unknown_shape_is_not_blamed_on_the_connection() {
        let (api, _request) = serve(200, r#"{"success":true}"#).await;

        let result = api
            .post::<_, String>("/api/launcher/auth/challenge", &[(); 0])
            .await;
        assert!(matches!(result, Err(ApiError::Response(_))));
    }

    #[tokio::test]
    async fn app_that_is_down_is_a_network_error() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        let api = ApiClient::new(Client::new(), &format!("http://{address}"));

        let result = api.send("/api/launcher/auth/challenge", &[(); 0]).await;
        assert!(matches!(result, Err(ApiError::Network(_))));
    }
}
