use std::{
    any::Any,
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};

use reqwest::{
    header::{HeaderMap, HeaderValue, ETAG, IF_NONE_MATCH, RETRY_AFTER},
    Client, Method, RequestBuilder, Response, StatusCode,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::error::{ApiError, ErrorBody, ErrorCode};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const VERSION_HEADER: &str = "X-Launcher-Version";
const PLATFORM_HEADER: &str = "X-Launcher-Platform";
/// The wait the app asks for is taken at face value up to this, the app's longest window: the hold and the wait the caller is told are the same.
const LONGEST_WAIT: Duration = Duration::from_secs(15 * 60);

/// The wait a server asks for with `Retry-After`, given in seconds or as an HTTP date. A date that has passed is no wait.
pub fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let value = headers.get(RETRY_AFTER)?.to_str().ok()?.trim();
    if let Ok(seconds) = value.parse() {
        return Some(Duration::from_secs(seconds));
    }
    let at = httpdate::parse_http_date(value).ok()?;
    Some(at.duration_since(SystemTime::now()).unwrap_or_default())
}

/// Which build of the launcher is calling. The app refuses a build it no longer serves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build {
    /// Plain semver, the version of the package.
    pub version: String,
    /// `{target}-{arch}` as in the update check path, for example `windows-x86_64`.
    pub platform: String,
}

impl Build {
    /// The headers that tell the app which build is calling. A value no header can carry is left out.
    pub fn headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in [
            (VERSION_HEADER, &self.version),
            (PLATFORM_HEADER, &self.platform),
        ] {
            match HeaderValue::from_str(value) {
                Ok(value) => {
                    headers.insert(name, value);
                }
                Err(_) => log::warn!("{name} cannot carry {value:?}, the app is not told"),
            }
        }
        headers
    }
}

/// Talks to the launcher endpoints of the main app. A path the app rate limited is not asked again before the wait the app asked for has passed: the answer is the same refusal, with the wait that is left. A path the app marks with an ETag is asked with that tag from then on, and an unchanged answer (a 304 without a body) is the last one again.
pub struct ApiClient {
    http: Client,
    base_url: String,
    headers: HeaderMap,
    held: Mutex<HashMap<String, Instant>>,
    validated: Mutex<HashMap<String, Validated>>,
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: T,
}

/// The last answer on a path the app marks with an ETag, as read. A path answers with one type, so the answer is kept behind that type and handed out again on a 304 without reading it anew.
#[derive(Clone)]
struct Validated {
    etag: HeaderValue,
    answer: Arc<dyn Any + Send + Sync>,
}

impl ApiClient {
    /// Every request tells the app which `build` is calling, so the app can turn an outdated one away.
    pub fn new(http: Client, base_url: &str, build: &Build) -> Self {
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            headers: build.headers(),
            held: Mutex::new(HashMap::new()),
            validated: Mutex::new(HashMap::new()),
        }
    }

    fn held(&self) -> std::sync::MutexGuard<'_, HashMap<String, Instant>> {
        match self.held.lock() {
            Ok(held) => held,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn validated(&self) -> std::sync::MutexGuard<'_, HashMap<String, Validated>> {
        match self.validated.lock() {
            Ok(validated) => validated,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// How much of the wait the app asked for on `path` is left, if any.
    fn hold_on(&self, path: &str) -> Option<Duration> {
        let now = Instant::now();
        let mut held = self.held();
        held.retain(|_, until| *until > now);
        held.get(route(path)).map(|until| *until - now)
    }

    fn hold(&self, path: &str, wait: Duration) {
        if wait.is_zero() {
            return;
        }
        log::info!(
            "{} is not asked again for {} s, as the app asked",
            route(path),
            wait.as_secs()
        );
        self.held()
            .insert(route(path).to_owned(), Instant::now() + wait);
    }

    fn request(&self, method: Method, path: &str, timeout: Duration) -> RequestBuilder {
        self.http
            .request(method, format!("{}{path}", self.base_url))
            .headers(self.headers.clone())
            .timeout(timeout)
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
        self.get_as_within(path, access_token, REQUEST_TIMEOUT)
            .await
    }

    pub(crate) async fn get_as_within<T>(
        &self,
        path: &str,
        access_token: &str,
        timeout: Duration,
    ) -> Result<T, ApiError>
    where
        T: DeserializeOwned,
    {
        let request = self
            .request(Method::GET, path, timeout)
            .bearer_auth(access_token);
        let response = self.answer(path, request).await?;
        Ok(response.json::<Envelope<T>>().await?.data)
    }

    /// `get_as` for a path the app marks with an ETag: the app is told which answer this launcher holds and answers an unchanged one with a 304 and no body, which is the held answer again.
    pub(crate) async fn get_as_validated<T>(
        &self,
        path: &str,
        access_token: &str,
    ) -> Result<T, ApiError>
    where
        T: DeserializeOwned + Clone + Send + Sync + 'static,
    {
        let held = self.validated().get(path).cloned();
        let kept = held
            .as_ref()
            .and_then(|held| held.answer.downcast_ref::<T>().cloned());
        let mut request = self
            .request(Method::GET, path, REQUEST_TIMEOUT)
            .bearer_auth(access_token);
        if let Some(held) = held.filter(|_| kept.is_some()) {
            request = request.header(IF_NONE_MATCH, held.etag);
        }
        let response = self.answer(path, request).await?;
        if let Some(kept) = kept.filter(|_| response.status() == StatusCode::NOT_MODIFIED) {
            return Ok(kept);
        }
        let etag = response.headers().get(ETAG).cloned();
        let answer = response.json::<Envelope<T>>().await?.data;
        let mut validated = self.validated();
        match etag {
            Some(etag) => {
                let answer = Arc::new(answer.clone());
                validated.insert(path.to_owned(), Validated { etag, answer });
            }
            None => {
                validated.remove(path);
            }
        }
        Ok(answer)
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
            .request(Method::POST, path, timeout)
            .bearer_auth(access_token)
            .json(body);
        let response = self.answer(path, request).await?;
        Ok(response.json::<Envelope<T>>().await?.data)
    }

    pub(crate) async fn send<B>(&self, path: &str, body: &B) -> Result<Response, ApiError>
    where
        B: Serialize + ?Sized,
    {
        let request = self.request(Method::POST, path, REQUEST_TIMEOUT).json(body);
        self.answer(path, request).await
    }

    async fn answer(&self, path: &str, request: RequestBuilder) -> Result<Response, ApiError> {
        if let Some(left) = self.hold_on(path) {
            return Err(ApiError::Refused {
                status: StatusCode::TOO_MANY_REQUESTS.as_u16(),
                code: None,
                message: String::new(),
                retry_after: Some(left),
            });
        }
        let response = request.send().await?;
        let status = response.status();
        if status.is_success() || status == StatusCode::NOT_MODIFIED {
            return Ok(response);
        }

        let retry_after = retry_after(response.headers()).map(|wait| wait.min(LONGEST_WAIT));
        let text = response.text().await.unwrap_or_default();
        let (code, message) = match serde_json::from_str::<ErrorBody>(&text) {
            Ok(body) => (body.error.code, body.message),
            Err(_) => (None, String::new()),
        };
        log::warn!("the app answered {path} with {status} ({code:?}): {message}");
        if status == StatusCode::UPGRADE_REQUIRED || code == Some(ErrorCode::UpdateRequired) {
            return Err(ApiError::UpdateRequired);
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            if let Some(wait) = retry_after {
                self.hold(path, wait);
            }
        }
        Err(ApiError::Refused {
            status: status.as_u16(),
            code,
            message,
            retry_after,
        })
    }
}

/// The path without its query: what the app rate limits.
fn route(path: &str) -> &str {
    path.split('?').next().unwrap_or(path)
}

#[cfg(test)]
pub(crate) mod tests {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        task::JoinHandle,
    };

    use super::*;

    pub(crate) fn build() -> Build {
        Build {
            version: "0.2.0".into(),
            platform: "windows-x86_64".into(),
        }
    }

    pub(crate) async fn serve(status: u16, body: &'static str) -> (ApiClient, JoinHandle<String>) {
        serve_with(status, String::new(), body).await
    }

    /// Answers one request with `status`, `headers` (each line ending in `\r\n`) and `body`, and then no more.
    async fn serve_with(
        status: u16,
        headers: String,
        body: &'static str,
    ) -> (ApiClient, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let request = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let request = read_request(&mut stream).await;
            let response = format!(
                "HTTP/1.1 {status} Answer\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).await.unwrap();
            request
        });
        let api = ApiClient::new(Client::new(), &format!("http://{address}/"), &build());
        (api, request)
    }

    /// Answers one request per body, in their order, and then no more.
    pub(crate) async fn serve_all(
        bodies: Vec<&'static str>,
    ) -> (ApiClient, JoinHandle<Vec<String>>) {
        serve_each(bodies.into_iter().map(|body| (200, "", body)).collect()).await
    }

    /// Answers one request per entry, in their order, each with its status, headers (each line ending in `\r\n`) and body, and then no more.
    pub(crate) async fn serve_each(
        answers: Vec<(u16, &'static str, &'static str)>,
    ) -> (ApiClient, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let requests = tokio::spawn(async move {
            let mut requests = Vec::new();
            for (status, headers, body) in answers {
                let (mut stream, _) = listener.accept().await.unwrap();
                requests.push(read_request(&mut stream).await);
                let response = format!(
                    "HTTP/1.1 {status} Answer\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(response.as_bytes()).await.unwrap();
            }
            requests
        });
        let api = ApiClient::new(Client::new(), &format!("http://{address}/"), &build());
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
        let api = ApiClient::new(Client::new(), &format!("http://{address}"), &build());

        let result = api.send("/api/launcher/auth/challenge", &[(); 0]).await;
        assert!(matches!(result, Err(ApiError::Network(_))));
    }

    #[tokio::test]
    async fn every_request_tells_the_app_which_build_is_calling() {
        let body = r#"{"success":true,"data":{"serverId":"abc123","expiresIn":60}}"#;
        let (api, request) = serve(200, body).await;

        api.challenge().await.ok().unwrap();

        let request = request.await.unwrap().to_ascii_lowercase();
        assert!(
            request.contains("\r\nx-launcher-version: 0.2.0\r\n"),
            "{request}"
        );
        assert!(
            request.contains("\r\nx-launcher-platform: windows-x86_64\r\n"),
            "{request}"
        );
    }

    #[tokio::test]
    async fn a_build_the_app_no_longer_serves_is_told_to_update() {
        let body = r#"{"success":false,"message":"This version of the launcher is no longer supported. Update the launcher to continue.","error":{"message":"x","statusCode":426,"code":"UPDATE_REQUIRED"}}"#;
        let (api, _request) = serve(426, body).await;

        let error = api.challenge().await.err().unwrap();

        assert!(matches!(error, ApiError::UpdateRequired));
        assert_eq!(error.code(), Some(ErrorCode::UpdateRequired));
    }

    #[tokio::test]
    async fn status_426_is_an_update_requirement_whatever_the_body_says() {
        let (api, _request) = serve(426, "Upgrade Required").await;

        let error = api.challenge().await.err().unwrap();

        assert!(matches!(error, ApiError::UpdateRequired));
    }

    const RATE_LIMIT: &str = r#"{"success":false,"message":"Too many requests, please try again later.","error":{"message":"Too many requests, please try again later.","statusCode":429}}"#;

    #[tokio::test]
    async fn rate_limit_carries_the_wait_the_app_asked_for() {
        let (api, _request) = serve_with(429, "Retry-After: 7\r\n".into(), RATE_LIMIT).await;

        let error = api.challenge().await.err().unwrap();

        let ApiError::Refused {
            status: 429,
            code: None,
            retry_after,
            ..
        } = error
        else {
            panic!("{error:?}");
        };
        assert_eq!(retry_after, Some(Duration::from_secs(7)));
    }

    #[tokio::test]
    async fn wait_given_as_a_date_is_counted_from_now() {
        let at = httpdate::fmt_http_date(SystemTime::now() + Duration::from_secs(30));
        let (api, _request) = serve_with(429, format!("Retry-After: {at}\r\n"), RATE_LIMIT).await;

        let error = api.challenge().await.err().unwrap();

        let ApiError::Refused {
            retry_after: Some(wait),
            ..
        } = error
        else {
            panic!("{error:?}");
        };
        assert!(
            wait > Duration::from_secs(20) && wait <= Duration::from_secs(30),
            "{wait:?}"
        );
    }

    #[tokio::test]
    async fn rate_limit_without_a_wait_or_an_unreadable_one_is_a_plain_refusal() {
        for headers in ["", "Retry-After: soon\r\n"] {
            let (api, _request) = serve_with(429, headers.into(), RATE_LIMIT).await;

            let error = api.challenge().await.err().unwrap();

            assert!(
                matches!(
                    error,
                    ApiError::Refused {
                        status: 429,
                        retry_after: None,
                        ..
                    }
                ),
                "{error:?}"
            );
        }
    }

    #[tokio::test]
    async fn a_rate_limited_path_is_not_asked_again_before_the_wait_has_passed() {
        let (api, _request) = serve_with(429, "Retry-After: 60\r\n".into(), RATE_LIMIT).await;
        api.challenge().await.err().unwrap();

        let again = api.challenge().await.err().unwrap();
        let ApiError::Refused {
            status: 429,
            retry_after: Some(left),
            ..
        } = again
        else {
            panic!("{again:?}");
        };
        assert!(left <= Duration::from_secs(60), "{left:?}");

        let other = api.send("/api/launcher/auth/verify", &[(); 0]).await;
        assert!(matches!(other, Err(ApiError::Network(_))), "{other:?}");
    }

    #[tokio::test]
    async fn a_wait_that_is_over_holds_nothing() {
        let (api, _request) = serve_with(429, "Retry-After: 0\r\n".into(), RATE_LIMIT).await;
        api.challenge().await.err().unwrap();

        let again = api.challenge().await.err().unwrap();

        assert!(matches!(again, ApiError::Network(_)), "{again:?}");
    }

    #[tokio::test]
    async fn a_wait_longer_than_the_longest_window_is_cut_to_it_for_the_caller_and_the_hold() {
        let (api, _request) =
            serve_with(429, "Retry-After: 99999999999\r\n".into(), RATE_LIMIT).await;

        for _ in 0..2 {
            let error = api.challenge().await.err().unwrap();
            let ApiError::Refused {
                retry_after: Some(wait),
                ..
            } = error
            else {
                panic!("{error:?}");
            };
            assert!(wait <= LONGEST_WAIT, "{wait:?}");
        }
    }

    #[test]
    fn the_same_route_is_held_whatever_its_query() {
        assert_eq!(
            route("/api/launcher/packs/x/releases?page=1"),
            "/api/launcher/packs/x/releases"
        );
        assert_eq!(route("/api/launcher/packs"), "/api/launcher/packs");
    }

    #[test]
    fn a_date_that_has_passed_is_no_wait() {
        let mut headers = HeaderMap::new();
        headers.insert(
            RETRY_AFTER,
            HeaderValue::from_static("Sun, 06 Nov 1994 08:49:37 GMT"),
        );
        assert_eq!(retry_after(&headers), Some(Duration::ZERO));

        headers.insert(RETRY_AFTER, HeaderValue::from_static(" 12 "));
        assert_eq!(retry_after(&headers), Some(Duration::from_secs(12)));

        headers.remove(RETRY_AFTER);
        assert_eq!(retry_after(&headers), None);
    }
}
