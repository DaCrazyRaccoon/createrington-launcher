use reqwest::Client;
use serde::de::DeserializeOwned;

use crate::{
    download::Downloader,
    error::{with_causes, InstallError},
    hash::Sha1,
    retry::{self, Failed, RETRIES},
};

const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;

pub(crate) async fn fetch_json<T: DeserializeOwned>(
    downloader: &Downloader,
    url: &str,
    sha1: Option<Sha1>,
) -> Result<T, InstallError> {
    let bytes = fetch_bytes(downloader, url, sha1).await?;
    serde_json::from_slice(&bytes).map_err(InstallError::Response)
}

pub(crate) async fn fetch_bytes(
    downloader: &Downloader,
    url: &str,
    sha1: Option<Sha1>,
) -> Result<Vec<u8>, InstallError> {
    fetch_bytes_within(downloader, url, sha1, MAX_PAGE_BYTES).await
}

/// Like `fetch_bytes`, for a file that may be larger than a page of metadata.
pub(crate) async fn fetch_bytes_within(
    downloader: &Downloader,
    url: &str,
    sha1: Option<Sha1>,
    limit: usize,
) -> Result<Vec<u8>, InstallError> {
    let mut retry = 0;
    loop {
        let Failed { error, asked } = match attempt(downloader.http(), url, sha1, limit).await {
            Ok(bytes) => return Ok(bytes),
            Err(failed) => failed,
        };
        if retry == RETRIES || !is_worth_retrying(&error) {
            return Err(error);
        }
        retry += 1;
        let wait = downloader.waits().before(retry, asked);
        log::warn!(
            "metadata request failed, retry {retry} of {RETRIES} follows in {} ms: {}",
            wait.as_millis(),
            with_causes(&error)
        );
        tokio::time::sleep(wait).await;
    }
}

fn is_worth_retrying(error: &InstallError) -> bool {
    match error {
        InstallError::Network(_) | InstallError::Mismatch => true,
        InstallError::Service { status } => retry::is_temporary(*status),
        _ => false,
    }
}

async fn attempt(
    http: &Client,
    url: &str,
    sha1: Option<Sha1>,
    limit: usize,
) -> Result<Vec<u8>, Failed<InstallError>> {
    let network = |source: reqwest::Error| InstallError::Network(source.without_url());

    let mut response = http.get(url).send().await.map_err(network)?;
    let status = response.status();
    if !status.is_success() {
        return Err(Failed {
            error: InstallError::Service {
                status: status.as_u16(),
            },
            asked: retry::asked_wait(&response),
        });
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(network)? {
        if bytes.len() + chunk.len() > limit {
            return Err(InstallError::Oversized.into());
        }
        bytes.extend_from_slice(&chunk);
    }
    if sha1.is_some_and(|sha1| Sha1::of(&bytes) != sha1) {
        return Err(InstallError::Mismatch.into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use serde::Deserialize;

    use super::*;
    use crate::testing::Site;

    #[derive(Debug, PartialEq, Deserialize)]
    struct Page {
        id: String,
    }

    #[tokio::test]
    async fn page_is_read_when_it_matches_its_hash() {
        let site = Site::open().await;
        let body = br#"{"id":"1.21.1"}"#;
        site.page("/version.json", body);

        let page: Page = fetch_json(
            &Downloader::for_tests(),
            &site.url("/version.json"),
            Some(Sha1::of(body)),
        )
        .await
        .unwrap();

        assert_eq!(page.id, "1.21.1");
        assert_eq!(site.requests().len(), 1);
    }

    #[tokio::test]
    async fn page_that_does_not_match_its_hash_is_refused_after_the_retries() {
        let site = Site::open().await;
        site.page("/version.json", br#"{"id":"1.21.1"}"#);

        let result = fetch_json::<Page>(
            &Downloader::for_tests(),
            &site.url("/version.json"),
            Some(Sha1::of(b"something else")),
        )
        .await;

        assert!(matches!(result, Err(InstallError::Mismatch)));
        assert_eq!(site.requests().len(), 4);
    }

    #[tokio::test]
    async fn page_larger_than_the_launcher_accepts_is_cut_off() {
        let site = Site::open().await;
        site.page("/endless.json", &vec![b' '; MAX_PAGE_BYTES + 1]);

        let result =
            fetch_json::<Page>(&Downloader::for_tests(), &site.url("/endless.json"), None).await;

        assert!(matches!(result, Err(InstallError::Oversized)));
        assert_eq!(site.requests().len(), 1);
    }

    #[tokio::test]
    async fn missing_page_is_not_asked_for_again() {
        let site = Site::open().await;

        let result =
            fetch_json::<Page>(&Downloader::for_tests(), &site.url("/missing.json"), None).await;

        assert!(matches!(result, Err(InstallError::Service { status: 404 })));
        assert_eq!(site.requests().len(), 1);
    }

    #[tokio::test]
    async fn refusal_that_can_pass_is_retried() {
        let site = Site::open().await;
        site.page("/version.json", br#"{"id":"1.21.1"}"#);
        site.refuse("/version.json", 503, 2, None);

        let page: Page = fetch_json(&Downloader::for_tests(), &site.url("/version.json"), None)
            .await
            .unwrap();

        assert_eq!(page.id, "1.21.1");
        assert_eq!(site.requests().len(), 3);
    }

    #[tokio::test]
    async fn wait_the_server_asks_for_is_kept() {
        let site = Site::open().await;
        site.page("/version.json", br#"{"id":"1.21.1"}"#);
        site.refuse("/version.json", 429, 1, Some(1));
        let started = Instant::now();

        let page: Page = fetch_json(&Downloader::for_tests(), &site.url("/version.json"), None)
            .await
            .unwrap();

        assert_eq!(page.id, "1.21.1");
        assert!(started.elapsed() >= Duration::from_secs(1));
        assert_eq!(site.requests().len(), 2);
    }

    #[tokio::test]
    async fn missing_page_and_unreadable_page_are_told_apart() {
        let site = Site::open().await;
        site.page("/broken.json", b"<html>");
        let downloader = Downloader::for_tests();

        let missing = fetch_json::<Page>(&downloader, &site.url("/missing.json"), None).await;
        assert!(matches!(
            missing,
            Err(InstallError::Service { status: 404 })
        ));

        let broken = fetch_json::<Page>(&downloader, &site.url("/broken.json"), None).await;
        assert!(matches!(broken, Err(InstallError::Response(_))));
    }
}
