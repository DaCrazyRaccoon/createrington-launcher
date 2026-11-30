use std::{
    io,
    net::{Ipv4Addr, Ipv6Addr},
    sync::Arc,
    time::Duration,
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinSet,
    time::timeout,
};

use crate::error::{AuthError, RedirectError};

const MAX_HEAD_BYTES: usize = 16 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(5);

const SUCCESS_PAGE: &str = "Almost there. You can close this tab and return to the launcher.";
const FAILURE_PAGE: &str =
    "Could not complete the sign-in. Close this tab and try again from the launcher.";

pub(crate) struct Loopback {
    listener: TcpListener,
    listener_v6: Option<TcpListener>,
    port: u16,
}

impl Loopback {
    pub(crate) async fn bind() -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let port = listener.local_addr()?.port();
        let listener_v6 = TcpListener::bind((Ipv6Addr::LOCALHOST, port)).await.ok();
        Ok(Self {
            listener,
            listener_v6,
            port,
        })
    }

    async fn accept(&self) -> io::Result<TcpStream> {
        let (stream, _) = match &self.listener_v6 {
            Some(listener_v6) => tokio::select! {
                accepted = self.listener.accept() => accepted,
                accepted = listener_v6.accept() => accepted,
            }?,
            None => self.listener.accept().await?,
        };
        Ok(stream)
    }

    pub(crate) fn redirect_uri(&self) -> String {
        format!("http://localhost:{}", self.port)
    }

    pub(crate) async fn receive(
        self,
        expected_state: &str,
        wait: Duration,
    ) -> Result<String, AuthError> {
        match timeout(wait, self.accept_redirect(expected_state)).await {
            Ok(result) => result,
            Err(_) => Err(AuthError::TimedOut),
        }
    }

    async fn accept_redirect(&self, expected_state: &str) -> Result<String, AuthError> {
        let expected_state: Arc<str> = expected_state.into();
        let mut answering = JoinSet::new();
        loop {
            tokio::select! {
                accepted = self.accept() => {
                    answering.spawn(answer(accepted?, expected_state.clone()));
                }
                Some(answered) = answering.join_next() => {
                    if let Ok(Some(redirect)) = answered {
                        return redirect.map_err(AuthError::from);
                    }
                }
            }
        }
    }
}

async fn answer(
    mut stream: TcpStream,
    expected_state: Arc<str>,
) -> Option<Result<String, RedirectError>> {
    let head = timeout(READ_TIMEOUT, read_head(&mut stream))
        .await
        .ok()?
        .ok()?;
    if head.is_empty() {
        return None;
    }
    let redirect = request_target(&head).and_then(|target| parse_redirect(target, &expected_state));
    let page = match redirect {
        Some(Ok(_)) => SUCCESS_PAGE,
        _ => FAILURE_PAGE,
    };
    let _ = respond(&mut stream, page).await;
    redirect
}

async fn read_head(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut head = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            break;
        }
        head.extend_from_slice(&chunk[..read]);
        if head.windows(4).any(|window| window == b"\r\n\r\n") || head.len() >= MAX_HEAD_BYTES {
            break;
        }
    }
    Ok(head)
}

async fn respond(stream: &mut TcpStream, message: &str) -> io::Result<()> {
    let body = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>Createrington Launcher</title></head>\
         <body style=\"margin:0;height:100vh;display:grid;place-items:center;\
         background:#0a0a0a;color:#fafafa;font-family:system-ui,sans-serif\">\
         <p>{message}</p></body></html>"
    );
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await?;
    stream.shutdown().await
}

fn request_target(head: &[u8]) -> Option<&str> {
    let head = std::str::from_utf8(head).ok()?;
    let mut parts = head.lines().next()?.split(' ');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("GET"), Some(target), Some(version)) if version.starts_with("HTTP/") => Some(target),
        _ => None,
    }
}

/// The authorization code of a request target such as `/?code=..&state=..`, or what the redirect carries in its place. `None` for a request that is not the redirect of this sign-in: another path, a parameter named twice, or a state that is not the expected one.
pub(crate) fn parse_redirect(
    target: &str,
    expected_state: &str,
) -> Option<Result<String, RedirectError>> {
    let (path, query) = target.split_once('?')?;
    if path != "/" {
        return None;
    }

    let mut code = None;
    let mut state = None;
    let mut error = None;
    let mut description = None;
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        let slot = match key.as_ref() {
            "code" => &mut code,
            "state" => &mut state,
            "error" => &mut error,
            "error_description" => &mut description,
            _ => continue,
        };
        if slot.replace(value.into_owned()).is_some() {
            return None;
        }
    }

    if state.as_deref() != Some(expected_state) {
        return None;
    }
    Some(match error {
        Some(error) => Err(RedirectError::Denied { error, description }),
        None => code
            .filter(|code| !code.is_empty())
            .ok_or(RedirectError::MissingCode),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AuthFailureKind;

    const STATE: &str = "expected-state";

    #[test]
    fn code_is_returned_when_the_state_matches() {
        let code = parse_redirect("/?code=M.C507_BAY.2.U.abc-123&state=expected-state", STATE);
        assert_eq!(code, Some(Ok("M.C507_BAY.2.U.abc-123".to_owned())));
    }

    #[test]
    fn parameter_order_does_not_matter_and_values_are_decoded() {
        let code = parse_redirect("/?state=expected-state&code=a%2Fb%2Bc", STATE);
        assert_eq!(code, Some(Ok("a/b+c".to_owned())));
    }

    #[test]
    fn a_request_with_another_state_or_none_is_not_the_redirect() {
        assert_eq!(parse_redirect("/?code=abc&state=someone-else", STATE), None);
        assert_eq!(parse_redirect("/?code=abc", STATE), None);
        assert_eq!(parse_redirect("/?code=abc&state=", STATE), None);
    }

    #[test]
    fn state_is_checked_before_an_error_is_believed() {
        assert_eq!(
            parse_redirect("/?error=access_denied&state=someone-else", STATE),
            None
        );
    }

    #[test]
    fn microsoft_error_is_reported_with_its_description() {
        let result = parse_redirect(
            "/?error=access_denied&error_description=The+user+denied+access&state=expected-state",
            STATE,
        );
        assert_eq!(
            result,
            Some(Err(RedirectError::Denied {
                error: "access_denied".into(),
                description: Some("The user denied access".into()),
            }))
        );
    }

    #[test]
    fn missing_or_empty_code_is_refused() {
        assert_eq!(
            parse_redirect("/?state=expected-state", STATE),
            Some(Err(RedirectError::MissingCode))
        );
        assert_eq!(
            parse_redirect("/?code=&state=expected-state", STATE),
            Some(Err(RedirectError::MissingCode))
        );
    }

    #[test]
    fn a_request_that_names_a_parameter_twice_is_not_the_redirect() {
        assert_eq!(
            parse_redirect("/?code=abc&code=def&state=expected-state", STATE),
            None
        );
        assert_eq!(
            parse_redirect(
                "/?code=abc&state=expected-state&state=expected-state",
                STATE
            ),
            None
        );
    }

    #[test]
    fn other_paths_and_bare_requests_are_not_the_redirect() {
        assert_eq!(parse_redirect("/favicon.ico", STATE), None);
        assert_eq!(
            parse_redirect("/callback?code=abc&state=expected-state", STATE),
            None
        );
        assert_eq!(parse_redirect("/", STATE), None);
    }

    #[test]
    fn target_is_read_from_the_request_line() {
        let head = b"GET /?code=abc&state=xyz HTTP/1.1\r\nHost: localhost:5000\r\n\r\n";
        assert_eq!(request_target(head), Some("/?code=abc&state=xyz"));
        assert_eq!(request_target(b"POST / HTTP/1.1\r\n\r\n"), None);
        assert_eq!(request_target(b"nonsense\r\n\r\n"), None);
        assert_eq!(request_target(b"\xff\xfe / HTTP/1.1\r\n\r\n"), None);
    }

    async fn send(port: u16, request: &str) -> String {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        response
    }

    #[tokio::test]
    async fn listener_hands_over_the_code_and_answers_the_browser() {
        let loopback = Loopback::bind().await.unwrap();
        let port = loopback.port;
        assert_eq!(loopback.redirect_uri(), format!("http://localhost:{port}"));

        let browser = tokio::spawn(async move {
            drop(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await);
            send(
                port,
                "GET /?code=abc&state=expected-state HTTP/1.1\r\nHost: localhost\r\n\r\n",
            )
            .await
        });

        let code = loopback.receive(STATE, Duration::from_secs(5)).await;
        assert_eq!(code.unwrap(), "abc");
        let response = browser.await.unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains(SUCCESS_PAGE));
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .is_err());
    }

    #[tokio::test]
    async fn listener_answers_on_the_ipv6_loopback_when_it_has_one() {
        let loopback = Loopback::bind().await.unwrap();
        if loopback.listener_v6.is_none() {
            return;
        }
        let port = loopback.port;
        let browser = tokio::spawn(async move {
            let mut stream = TcpStream::connect((Ipv6Addr::LOCALHOST, port))
                .await
                .unwrap();
            let request = "GET /?code=abc&state=expected-state HTTP/1.1\r\nHost: localhost\r\n\r\n";
            stream.write_all(request.as_bytes()).await.unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).await.unwrap();
            response
        });

        let code = loopback.receive(STATE, Duration::from_secs(5)).await;
        assert_eq!(code.unwrap(), "abc");
        assert!(browser.await.unwrap().contains(SUCCESS_PAGE));
    }

    #[tokio::test]
    async fn listener_keeps_listening_after_requests_that_are_not_the_redirect() {
        let loopback = Loopback::bind().await.unwrap();
        let port = loopback.port;
        let browser = tokio::spawn(async move {
            let mut strays = Vec::new();
            for request in [
                "GET /?code=abc&state=forged HTTP/1.1\r\nHost: localhost\r\n\r\n",
                "GET /?code=abc HTTP/1.1\r\nHost: localhost\r\n\r\n",
                "GET /favicon.ico HTTP/1.1\r\nHost: localhost\r\n\r\n",
                "POST /?code=abc&state=expected-state HTTP/1.1\r\nHost: localhost\r\n\r\n",
                "nonsense\r\n\r\n",
            ] {
                strays.push(send(port, request).await);
            }
            let redirect = send(
                port,
                "GET /?code=real&state=expected-state HTTP/1.1\r\nHost: localhost\r\n\r\n",
            )
            .await;
            (strays, redirect)
        });

        let code = loopback.receive(STATE, Duration::from_secs(5)).await;
        assert_eq!(code.unwrap(), "real");
        let (strays, redirect) = browser.await.unwrap();
        for stray in strays {
            assert!(stray.contains(FAILURE_PAGE), "{stray}");
        }
        assert!(redirect.contains(SUCCESS_PAGE));
    }

    #[tokio::test]
    async fn a_connection_that_says_nothing_does_not_hold_the_redirect_up() {
        let loopback = Loopback::bind().await.unwrap();
        let port = loopback.port;
        let silent = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .unwrap();
        let mut half_said = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .unwrap();
        half_said.write_all(b"GET /?code=abc&sta").await.unwrap();
        let browser = tokio::spawn(async move {
            send(
                port,
                "GET /?code=real&state=expected-state HTTP/1.1\r\nHost: localhost\r\n\r\n",
            )
            .await
        });

        let code = loopback.receive(STATE, READ_TIMEOUT / 2).await;
        assert_eq!(code.unwrap(), "real");
        assert!(browser.await.unwrap().contains(SUCCESS_PAGE));
        drop((silent, half_said));
    }

    #[tokio::test]
    async fn a_redirect_of_this_sign_in_ends_it_whatever_it_carries() {
        for (request, kind) in [
            (
                "GET /?error=access_denied&state=expected-state HTTP/1.1\r\n\r\n",
                AuthFailureKind::Denied,
            ),
            (
                "GET /?state=expected-state HTTP/1.1\r\n\r\n",
                AuthFailureKind::Redirect,
            ),
        ] {
            let loopback = Loopback::bind().await.unwrap();
            let port = loopback.port;
            let browser = tokio::spawn(async move { send(port, request).await });

            let result = loopback.receive(STATE, Duration::from_secs(5)).await;
            assert_eq!(result.unwrap_err().kind(), kind);
            assert!(browser.await.unwrap().contains(FAILURE_PAGE));
        }
    }

    #[tokio::test]
    async fn listener_times_out_when_nobody_comes_back() {
        let loopback = Loopback::bind().await.unwrap();
        let result = loopback.receive(STATE, Duration::from_millis(50)).await;
        assert!(matches!(result, Err(AuthError::TimedOut)));
    }
}
