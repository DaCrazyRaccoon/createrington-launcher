use launcher_core::causes::with_causes;
use reqwest::Client;
use serde::de::DeserializeOwned;

use crate::{
    download::Downloader,
    error::InstallError,
    hash::Sha1,
    progress::Progress,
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
    fetch(downloader, url, sha1, limit, None).await
}

/// Like `fetch_bytes_within`, counting the bytes into `progress` as they arrive when the server says how many there are. The size is expected once, and an attempt that fails takes back what it counted.
pub(crate) async fn fetch_counted(
    downloader: &Downloader,
    url: &str,
    sha1: Option<Sha1>,
    limit: usize,
    progress: &Progress,
) -> Result<Vec<u8>, InstallError> {
    fetch(downloader, url, sha1, limit, Some(progress)).await
}

/// The SHA-1 a Maven publishes next to the file at `url`, as `url.sha1`. An answer that is no hash is a mismatch: the server sent something other than what the publisher put there. `name` is what the log calls the file.
pub(crate) async fn published_sha1(
    downloader: &Downloader,
    url: &str,
    name: &str,
) -> Result<Sha1, InstallError> {
    let published = fetch_bytes(downloader, &format!("{url}.sha1"), None).await?;
    String::from_utf8_lossy(&published)
        .trim()
        .parse()
        .map_err(|_| {
            log::error!("the published hash of {name} is not a hash");
            InstallError::Mismatch
        })
}

async fn fetch(
    downloader: &Downloader,
    url: &str,
    sha1: Option<Sha1>,
    limit: usize,
    progress: Option<&Progress>,
) -> Result<Vec<u8>, InstallError> {
    let mut counter = Counter {
        progress,
        expected: 0,
        counted: 0,
    };
    let mut retry = 0;
    loop {
        let attempted = attempt(downloader.http(), url, sha1, limit, &mut counter).await;
        let Failed { error, asked } = match attempted {
            Ok(bytes) => return Ok(bytes),
            Err(failed) => failed,
        };
        counter.take_back();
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

struct Counter<'a> {
    progress: Option<&'a Progress>,
    expected: u64,
    counted: u64,
}

impl Counter<'_> {
    fn announce(&mut self, length: Option<u64>) {
        let Some(progress) = self.progress else {
            return;
        };
        match length {
            Some(length) if length > self.expected => {
                progress.expect(length - self.expected);
                self.expected = length;
            }
            None if self.expected == 0 => self.progress = None,
            _ => {}
        }
    }

    fn count(&mut self, bytes: usize) {
        if let Some(progress) = self.progress {
            let counted = (bytes as u64).min(self.expected - self.counted);
            progress.advance(counted);
            self.counted += counted;
        }
    }

    fn take_back(&mut self) {
        if let Some(progress) = self.progress {
            progress.retreat(self.counted);
        }
        self.counted = 0;
    }
}

async fn attempt(
    http: &Client,
    url: &str,
    sha1: Option<Sha1>,
    limit: usize,
    counter: &mut Counter<'_>,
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
    counter.announce(response.content_length());
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(network)? {
        if bytes.len() + chunk.len() > limit {
            return Err(InstallError::Oversized.into());
        }
        bytes.extend_from_slice(&chunk);
        counter.count(chunk.len());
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
        assert_eq!(site.targets().len(), 1);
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
        assert_eq!(site.targets().len(), 4);
    }

    #[tokio::test]
    async fn hash_published_next_to_a_file_is_read_and_anything_else_there_is_a_mismatch() {
        let site = Site::open().await;
        let downloader = Downloader::for_tests();
        let url = site.url("/maven/asm.jar");
        let sha1 = Sha1::of(b"asm");

        site.page("/maven/asm.jar.sha1", format!("{sha1}\n"));
        assert_eq!(
            published_sha1(&downloader, &url, "asm").await.unwrap(),
            sha1
        );

        site.page("/maven/asm.jar.sha1", b"<html>");
        let broken = published_sha1(&downloader, &url, "asm").await;
        assert!(matches!(broken, Err(InstallError::Mismatch)));

        let missing = published_sha1(&downloader, &site.url("/maven/none.jar"), "none").await;
        assert!(matches!(
            missing,
            Err(InstallError::Service { status: 404 })
        ));
    }

    #[tokio::test]
    async fn counted_file_is_expected_once_and_failed_attempts_are_taken_back() {
        let site = Site::open().await;
        let body = b"installer bytes";
        site.page("/installer.jar", body);
        let downloader = Downloader::for_tests();
        let progress = Progress::new();

        let wrong = Some(Sha1::of(b"something else"));
        let refused = fetch_counted(
            &downloader,
            &site.url("/installer.jar"),
            wrong,
            1024,
            &progress,
        )
        .await;
        assert!(matches!(refused, Err(InstallError::Mismatch)));
        assert_eq!(site.targets().len(), 4);
        let length = body.len() as u64;
        assert_eq!(
            (progress.snapshot().done, progress.snapshot().total),
            (0, length)
        );

        let progress = Progress::new();
        let right = Some(Sha1::of(body));
        let bytes = fetch_counted(
            &downloader,
            &site.url("/installer.jar"),
            right,
            1024,
            &progress,
        )
        .await
        .unwrap();
        assert_eq!(bytes, body);
        assert_eq!(
            (progress.snapshot().done, progress.snapshot().total),
            (length, length)
        );
    }

    #[test]
    fn a_retry_without_a_size_counts_against_the_size_announced_before() {
        let progress = Progress::new();
        let mut counter = Counter {
            progress: Some(&progress),
            expected: 0,
            counted: 0,
        };
        counter.announce(Some(10));
        counter.count(6);
        counter.take_back();
        counter.announce(None);
        counter.count(8);
        counter.count(8);
        assert_eq!(
            (progress.snapshot().done, progress.snapshot().total),
            (10, 10)
        );

        let without_size = Progress::new();
        let mut counter = Counter {
            progress: Some(&without_size),
            expected: 0,
            counted: 0,
        };
        counter.announce(None);
        counter.count(8);
        counter.announce(Some(10));
        counter.count(8);
        assert_eq!(without_size.snapshot(), Progress::new().snapshot());
    }

    #[tokio::test]
    async fn page_larger_than_the_launcher_accepts_is_cut_off() {
        let site = Site::open().await;
        site.page("/endless.json", vec![b' '; MAX_PAGE_BYTES + 1]);

        let result =
            fetch_json::<Page>(&Downloader::for_tests(), &site.url("/endless.json"), None).await;

        assert!(matches!(result, Err(InstallError::Oversized)));
        assert_eq!(site.targets().len(), 1);
    }

    #[tokio::test]
    async fn missing_page_is_not_asked_for_again() {
        let site = Site::open().await;

        let result =
            fetch_json::<Page>(&Downloader::for_tests(), &site.url("/missing.json"), None).await;

        assert!(matches!(result, Err(InstallError::Service { status: 404 })));
        assert_eq!(site.targets().len(), 1);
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
        assert_eq!(site.targets().len(), 3);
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
        assert_eq!(site.targets().len(), 2);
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
