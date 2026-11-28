use std::time::Duration;

const USER_AGENT: &str = concat!(
    "matejhozlar/createrington-launcher/",
    env!("CARGO_PKG_VERSION"),
    " (createrington.com)"
);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// What every HTTP client of the launcher starts from: its name, and ten seconds to reach a server. The caller adds its own timeout for the whole request and what else it needs.
pub fn client_builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(CONNECT_TIMEOUT)
}

/// Why the body of an answer was not taken.
#[derive(Debug, thiserror::Error)]
pub enum BodyError {
    #[error(transparent)]
    Download(#[from] reqwest::Error),
    #[error("the answer is longer than the {most} bytes it may be")]
    TooLong { most: usize },
}

/// The body of `response`, read no further than `most` bytes. A longer one is `TooLong`: at once when the answer says how long it is, else at the chunk that takes it over.
pub async fn body_within(
    mut response: reqwest::Response,
    most: usize,
) -> Result<Vec<u8>, BodyError> {
    let announced = response.content_length();
    if announced.is_some_and(|length| length > most as u64) {
        return Err(BodyError::TooLong { most });
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if body.len() + chunk.len() > most {
            return Err(BodyError::TooLong { most });
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use launcher_testing::Site;

    use super::*;

    #[test]
    fn the_name_carries_the_version_and_where_to_ask() {
        let version = env!("CARGO_PKG_VERSION");
        assert_eq!(
            USER_AGENT,
            format!("matejhozlar/createrington-launcher/{version} (createrington.com)")
        );
    }

    #[tokio::test]
    async fn a_client_names_the_launcher_to_the_server() {
        let site = Site::open().await;
        site.page("/", "ok");
        let client = client_builder().build().unwrap();

        client.get(site.url("/")).send().await.unwrap();

        assert_eq!(site.requests()[0].header("user-agent"), Some(USER_AGENT));
    }

    #[tokio::test]
    async fn a_body_is_taken_up_to_its_limit_and_no_further() {
        let site = Site::open().await;
        site.page("/short", "0123456789");
        site.page("/long", "0123456789a");
        site.answer(
            "/unannounced",
            200,
            "Transfer-Encoding: chunked\r\n",
            "6\r\n012345\r\n5\r\n6789a\r\n0\r\n\r\n",
        );
        let client = client_builder().build().unwrap();
        let asked = async |path: &str| {
            let response = client.get(site.url(path)).send().await.unwrap();
            let announced = response.content_length();
            (announced, body_within(response, 10).await)
        };

        let (_, short) = asked("/short").await;
        let (_, long) = asked("/long").await;
        let (announced, unannounced) = asked("/unannounced").await;

        assert_eq!(short.unwrap(), b"0123456789");
        assert!(matches!(long, Err(BodyError::TooLong { most: 10 })));
        assert_eq!(announced, None);
        assert!(matches!(unannounced, Err(BodyError::TooLong { most: 10 })));
    }
}
