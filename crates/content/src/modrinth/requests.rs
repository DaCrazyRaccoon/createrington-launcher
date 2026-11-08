use std::{
    sync::PoisonError,
    time::{Duration, Instant},
};

use launcher_api::ProjectSource;
use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde::{de::DeserializeOwned, Serialize};

use super::Modrinth;
use crate::error::ContentError;

/// Longer than this, and a request is refused instead of waiting for Modrinth's rate limit window.
const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// Modrinth holds the client off this long at most, whatever its headers say: an absurd value would overflow the clock.
const LONGEST_HOLD: Duration = Duration::from_secs(60 * 60);
const WAIT_WHEN_NOT_TOLD: Duration = Duration::from_secs(1);
const LIMIT_REMAINING: &str = "x-ratelimit-remaining";
const LIMIT_RESET: &str = "x-ratelimit-reset";
const RETRY_AFTER: &str = "retry-after";

fn header_seconds(response: &Response, name: &str) -> Option<u64> {
    response
        .headers()
        .get(name)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
}

impl Modrinth {
    pub(super) async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T, ContentError> {
        self.ask(path, |http, url| http.get(url).query(query)).await
    }

    pub(super) async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
    ) -> Result<T, ContentError> {
        self.ask(path, |http, url| http.post(url).json(body)).await
    }

    async fn ask<T: DeserializeOwned>(
        &self,
        path: &str,
        request: impl Fn(&Client, &str) -> RequestBuilder,
    ) -> Result<T, ContentError> {
        let site = ProjectSource::Modrinth;
        let url = format!("{}{path}", self.base_url);
        let mut retried = false;
        loop {
            self.wait_for_window().await?;
            let response =
                request(&self.http, &url)
                    .send()
                    .await
                    .map_err(|source| ContentError::Network {
                        site: site.clone(),
                        source,
                    })?;
            self.note_window(&response);
            let status = response.status();
            if status == StatusCode::TOO_MANY_REQUESTS && !retried {
                retried = true;
                let wait = header_seconds(&response, LIMIT_RESET)
                    .or_else(|| header_seconds(&response, RETRY_AFTER))
                    .map(Duration::from_secs)
                    .unwrap_or(WAIT_WHEN_NOT_TOLD)
                    .min(LONGEST_HOLD);
                log::info!("Modrinth refused {path} for its rate limit, asking again in {wait:?}");
                self.hold(wait);
                continue;
            }
            if status.is_success() {
                return response
                    .json()
                    .await
                    .map_err(|source| ContentError::Response { site, source });
            }
            if status == StatusCode::NOT_FOUND {
                return Err(ContentError::NotFound { site });
            }
            let status = status.as_u16();
            if status == 429 || status >= 500 {
                log::warn!("Modrinth answered {path} with {status}");
                return Err(ContentError::Unavailable { site, status });
            }
            let message = response.text().await.unwrap_or_default();
            log::warn!("Modrinth refused {path} with {status}: {message}");
            return Err(ContentError::Refused {
                site,
                status,
                message,
            });
        }
    }

    fn note_window(&self, response: &Response) {
        if header_seconds(response, LIMIT_REMAINING) != Some(0) {
            return;
        }
        if let Some(seconds) = header_seconds(response, LIMIT_RESET) {
            self.hold(Duration::from_secs(seconds));
        }
    }

    fn hold(&self, wait: Duration) {
        let until = Instant::now() + wait.min(LONGEST_HOLD);
        let mut not_before = self
            .not_before
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if not_before.is_none_or(|held| held < until) {
            *not_before = Some(until);
        }
    }

    async fn wait_for_window(&self) -> Result<(), ContentError> {
        let until = *self
            .not_before
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(until) = until else {
            return Ok(());
        };
        let wait = until.saturating_duration_since(Instant::now());
        if wait.is_zero() {
            return Ok(());
        }
        if wait > LONGEST_WAIT {
            return Err(ContentError::Unavailable {
                site: ProjectSource::Modrinth,
                status: 429,
            });
        }
        log::info!("waiting {wait:?} for Modrinth's rate limit window");
        tokio::time::sleep(wait).await;
        Ok(())
    }
}
