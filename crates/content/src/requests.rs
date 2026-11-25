use std::{
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use launcher_api::{retry_after, ProjectSource};
use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde::{de::DeserializeOwned, Serialize};

use crate::error::ContentError;

const LONGEST_WAIT: Duration = Duration::from_secs(60);
const LONGEST_HOLD: Duration = Duration::from_secs(5 * 60);
const WAIT_WHEN_NOT_TOLD: Duration = Duration::from_secs(1);
const LIMIT_REMAINING: &str = "x-ratelimit-remaining";
const LIMIT_RESET: &str = "x-ratelimit-reset";

/// Where the sites differ in how they are asked.
pub(crate) struct Rules {
    pub(crate) site: ProjectSource,
    /// The site as the log names it.
    pub(crate) name: &'static str,
    /// How long the site is left alone after it could not be reached, every question refused without a request so that none waits out the timeout again. `None` for a site nobody else answers for: it is asked again at once.
    pub(crate) unreachable_hold: Option<Duration>,
    /// Whether every answer says what is left of the rate limit window, in `x-ratelimit-remaining` and `x-ratelimit-reset`.
    pub(crate) names_its_window: bool,
    /// Whether the site is asked with a key, which it refuses with a 401 or a 403.
    pub(crate) has_key: bool,
}

/// One site asked over HTTP within its rate limit. A pause the site asks for is waited out when it is short and answered with `Unavailable` when it is long, never longer than five minutes whatever the site says, and a refusal for the rate limit is asked again once.
pub(crate) struct Requests {
    http: Client,
    base_url: String,
    rules: Rules,
    hold: Mutex<Option<Hold>>,
}

#[derive(Clone, Copy)]
struct Hold {
    until: Instant,
    reason: HoldReason,
}

#[derive(Clone, Copy)]
enum HoldReason {
    RateLimit,
    Unreachable,
}

/// `None` in place of `NotFound`, for a question the site may have no answer to.
pub(crate) fn if_found<T>(answer: Result<T, ContentError>) -> Result<Option<T>, ContentError> {
    match answer {
        Ok(answer) => Ok(Some(answer)),
        Err(ContentError::NotFound { .. }) => Ok(None),
        Err(error) => Err(error),
    }
}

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

impl Requests {
    pub(crate) fn new(http: Client, base_url: &str, rules: Rules) -> Self {
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            rules,
            hold: Mutex::new(None),
        }
    }

    /// `NotFound` when the site answers 404.
    pub(crate) async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T, ContentError> {
        self.ask(path, |http, url| http.get(url).query(query)).await
    }

    /// `NotFound` when the site answers 404.
    pub(crate) async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
    ) -> Result<T, ContentError> {
        self.ask(path, |http, url| http.post(url).json(body)).await
    }

    fn site(&self) -> ProjectSource {
        self.rules.site.clone()
    }

    async fn ask<T: DeserializeOwned>(
        &self,
        path: &str,
        request: impl Fn(&Client, &str) -> RequestBuilder,
    ) -> Result<T, ContentError> {
        let name = self.rules.name;
        let site = self.site();
        let url = format!("{}{path}", self.base_url);
        let mut retried = false;
        loop {
            self.wait_for_window().await?;
            let response = match request(&self.http, &url).send().await {
                Ok(response) => response,
                Err(source) => {
                    log::warn!("{name} could not be reached for {path}: {source}");
                    if let Some(wait) = self.rules.unreachable_hold {
                        self.hold(wait, HoldReason::Unreachable);
                    }
                    return Err(ContentError::Network { site, source });
                }
            };
            self.note_window(&response);
            let status = response.status();
            if status == StatusCode::TOO_MANY_REQUESTS && !retried {
                retried = true;
                let wait = self
                    .window_reset(&response)
                    .or_else(|| retry_after(response.headers()))
                    .unwrap_or(WAIT_WHEN_NOT_TOLD)
                    .min(LONGEST_HOLD);
                log::info!("{name} refused {path} for its rate limit, asking again in {wait:?}");
                self.hold(wait, HoldReason::RateLimit);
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
            let refuses_key = status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN;
            if self.rules.has_key && refuses_key {
                log::warn!("{name} refused the key on {path} with {status}");
                return Err(ContentError::KeyRefused { site });
            }
            let status = status.as_u16();
            if status == 429 || status >= 500 {
                log::warn!("{name} answered {path} with {status}");
                return Err(ContentError::Unavailable { site, status });
            }
            let message = response.text().await.unwrap_or_default();
            log::warn!("{name} refused {path} with {status}: {message}");
            return Err(ContentError::Refused {
                site,
                status,
                message,
            });
        }
    }

    fn window_reset(&self, response: &Response) -> Option<Duration> {
        if !self.rules.names_its_window {
            return None;
        }
        header_seconds(response, LIMIT_RESET).map(Duration::from_secs)
    }

    fn note_window(&self, response: &Response) {
        if header_seconds(response, LIMIT_REMAINING) != Some(0) {
            return;
        }
        if let Some(wait) = self.window_reset(response) {
            self.hold(wait, HoldReason::RateLimit);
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
        let site = self.site();
        match hold.reason {
            HoldReason::Unreachable => Err(ContentError::Unreachable { site }),
            HoldReason::RateLimit if wait > LONGEST_WAIT => {
                Err(ContentError::Unavailable { site, status: 429 })
            }
            HoldReason::RateLimit => {
                log::info!(
                    "waiting {wait:?} for {}'s rate limit window",
                    self.rules.name
                );
                tokio::time::sleep(wait).await;
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests;
