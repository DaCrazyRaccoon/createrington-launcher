use std::{
    sync::PoisonError,
    time::{Duration, Instant},
};

use launcher_api::ProjectSource;
use reqwest::{Client, RequestBuilder, StatusCode};
use serde::{de::DeserializeOwned, Serialize};

use super::CurseforgeApi;
use crate::error::ContentError;

/// Longer than this, and a request is refused instead of waiting for CurseForge's rate limit.
const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// CurseForge holds the client off this long at most, whatever its headers say: a bogus value would keep the key idle for hours, or overflow the clock. Longer than `LONGEST_WAIT`, so a long hold is not waited out but refused at once.
const LONGEST_HOLD: Duration = Duration::from_secs(5 * 60);
/// After CurseForge could not be reached, questions are refused this long without a request, instead of each waiting out the connect timeout.
const UNREACHABLE_HOLD: Duration = Duration::from_secs(30);
const WAIT_WHEN_NOT_TOLD: Duration = Duration::from_secs(1);
const RETRY_AFTER: &str = "retry-after";

/// Until when CurseForge is not asked, and why: the reason decides what a question gets meanwhile.
#[derive(Clone, Copy)]
pub(super) struct Hold {
    until: Instant,
    reason: HoldReason,
}

#[derive(Clone, Copy)]
enum HoldReason {
    /// CurseForge asked for a pause. A short remainder is waited out, a long one refused.
    RateLimit,
    /// CurseForge could not be reached. Refused at once, so no question waits out the timeout again.
    Unreachable,
}

fn header_seconds(response: &reqwest::Response, name: &str) -> Option<u64> {
    response
        .headers()
        .get(name)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
}

impl CurseforgeApi {
    pub(super) async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<Option<T>, ContentError> {
        self.ask(path, |http, url| http.get(url).query(query)).await
    }

    pub(super) async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
    ) -> Result<Option<T>, ContentError> {
        self.ask(path, |http, url| http.post(url).json(body)).await
    }

    /// `None` when CurseForge answers 404: no such project or file, or none of the IDs asked for.
    async fn ask<T: DeserializeOwned>(
        &self,
        path: &str,
        request: impl Fn(&Client, &str) -> RequestBuilder,
    ) -> Result<Option<T>, ContentError> {
        let site = ProjectSource::Curseforge;
        let url = format!("{}{path}", self.base_url);
        let mut retried = false;
        loop {
            self.wait_for_window().await?;
            let response = match request(&self.http, &url).send().await {
                Ok(response) => response,
                Err(source) => {
                    log::warn!("CurseForge could not be reached for {path}: {source}");
                    self.hold(UNREACHABLE_HOLD, HoldReason::Unreachable);
                    return Err(ContentError::Network { site, source });
                }
            };
            let status = response.status();
            if status == StatusCode::TOO_MANY_REQUESTS && !retried {
                retried = true;
                let wait = header_seconds(&response, RETRY_AFTER)
                    .map(Duration::from_secs)
                    .unwrap_or(WAIT_WHEN_NOT_TOLD)
                    .min(LONGEST_HOLD);
                log::info!(
                    "CurseForge refused {path} for its rate limit, asking again in {wait:?}"
                );
                self.hold(wait, HoldReason::RateLimit);
                continue;
            }
            if status.is_success() {
                return response
                    .json()
                    .await
                    .map(Some)
                    .map_err(|source| ContentError::Response { site, source });
            }
            if status == StatusCode::NOT_FOUND {
                return Ok(None);
            }
            if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
                log::warn!("CurseForge refused the key on {path} with {status}");
                return Err(ContentError::KeyRefused { site });
            }
            let status = status.as_u16();
            if status == 429 || status >= 500 {
                log::warn!("CurseForge answered {path} with {status}");
                return Err(ContentError::Unavailable { site, status });
            }
            let message = response.text().await.unwrap_or_default();
            log::warn!("CurseForge refused {path} with {status}: {message}");
            return Err(ContentError::Refused {
                site,
                status,
                message,
            });
        }
    }

    fn hold(&self, wait: Duration, reason: HoldReason) {
        let until = Instant::now() + wait.min(LONGEST_HOLD);
        let mut hold = self.hold.lock().unwrap_or_else(PoisonError::into_inner);
        if hold.is_none_or(|held| held.until < until) {
            *hold = Some(Hold { until, reason });
        }
    }

    async fn wait_for_window(&self) -> Result<(), ContentError> {
        let hold = *self.hold.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(hold) = hold else {
            return Ok(());
        };
        let wait = hold.until.saturating_duration_since(Instant::now());
        if wait.is_zero() {
            return Ok(());
        }
        let site = ProjectSource::Curseforge;
        match hold.reason {
            HoldReason::Unreachable => Err(ContentError::Unreachable { site }),
            HoldReason::RateLimit if wait > LONGEST_WAIT => {
                Err(ContentError::Unavailable { site, status: 429 })
            }
            HoldReason::RateLimit => {
                log::info!("waiting {wait:?} for CurseForge's rate limit window");
                tokio::time::sleep(wait).await;
                Ok(())
            }
        }
    }
}
