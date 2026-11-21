use std::time::{Duration, Instant};

use launcher_api::ProjectSource;
use reqwest::Client;
use serde::de::IgnoredAny;

use super::*;
use crate::testing::Site;

fn rules() -> Rules {
    Rules {
        site: ProjectSource::Modrinth,
        name: "The site",
        unreachable_hold: None,
        names_its_window: false,
        has_key: false,
    }
}

fn asking(site: &Site, rules: Rules) -> Requests {
    Requests::new(Client::new(), &site.url("/"), rules)
}

#[tokio::test]
async fn a_retry_after_given_as_a_date_is_read() {
    let site = Site::open().await;
    site.once(
        "/thing",
        429,
        "Retry-After: Wed, 21 Oct 2015 07:28:00 GMT\r\n",
        "",
    );
    site.page("/thing", "{}");
    let requests = asking(&site, rules());

    let started = Instant::now();
    requests.get::<IgnoredAny>("/thing", &[]).await.unwrap();

    assert!(
        started.elapsed() < Duration::from_millis(900),
        "a date that has passed is no wait"
    );
    assert_eq!(site.requests().len(), 2);
}

#[tokio::test]
async fn a_missing_answer_is_not_found_and_nothing_when_it_may_be_missing() {
    let site = Site::open().await;
    site.answer("/thing", 404, "", "");
    let requests = asking(&site, rules());

    let error = requests.get::<IgnoredAny>("/thing", &[]).await.unwrap_err();
    let nothing = if_found(requests.get::<IgnoredAny>("/thing", &[]).await).unwrap();

    assert!(matches!(
        error,
        ContentError::NotFound {
            site: ProjectSource::Modrinth
        }
    ));
    assert!(nothing.is_none());
}

#[tokio::test]
async fn only_a_site_asked_with_a_key_answers_that_the_key_was_refused() {
    let site = Site::open().await;
    site.answer("/thing", 403, "", "no");
    let without_key = asking(&site, rules());
    let with_key = asking(
        &site,
        Rules {
            has_key: true,
            ..rules()
        },
    );

    let refused = without_key
        .post::<IgnoredAny>("/thing", &[1])
        .await
        .unwrap_err();
    let key_refused = with_key
        .post::<IgnoredAny>("/thing", &[1])
        .await
        .unwrap_err();

    assert!(
        matches!(refused, ContentError::Refused { status: 403, ref message, .. } if message == "no")
    );
    assert!(matches!(key_refused, ContentError::KeyRefused { .. }));
}

#[tokio::test]
async fn only_a_site_that_names_its_window_is_held_by_the_window_headers() {
    let site = Site::open().await;
    site.answer(
        "/thing",
        200,
        "X-Ratelimit-Remaining: 0\r\nX-Ratelimit-Reset: 3600\r\n",
        "{}",
    );
    let unnamed = asking(&site, rules());
    let named = asking(
        &site,
        Rules {
            names_its_window: true,
            ..rules()
        },
    );

    unnamed.get::<IgnoredAny>("/thing", &[]).await.unwrap();
    unnamed.get::<IgnoredAny>("/thing", &[]).await.unwrap();
    named.get::<IgnoredAny>("/thing", &[]).await.unwrap();
    let error = named.get::<IgnoredAny>("/thing", &[]).await.unwrap_err();

    assert!(matches!(
        error,
        ContentError::Unavailable { status: 429, .. }
    ));
    assert_eq!(site.requests().len(), 3);
}

#[tokio::test]
async fn an_unreachable_site_is_left_alone_only_for_as_long_as_its_rules_say() {
    let unreachable = launcher_testing::unreachable_url();
    let asked_again = Requests::new(Client::new(), &unreachable, rules());
    let left_alone = Requests::new(
        Client::new(),
        &unreachable,
        Rules {
            unreachable_hold: Some(Duration::from_secs(30)),
            ..rules()
        },
    );

    for _ in 0..2 {
        let error = asked_again
            .get::<IgnoredAny>("/thing", &[])
            .await
            .unwrap_err();
        assert!(matches!(error, ContentError::Network { .. }), "{error:?}");
    }
    let first = left_alone
        .get::<IgnoredAny>("/thing", &[])
        .await
        .unwrap_err();
    let second = left_alone
        .get::<IgnoredAny>("/thing", &[])
        .await
        .unwrap_err();

    assert!(matches!(first, ContentError::Network { .. }), "{first:?}");
    assert!(
        matches!(second, ContentError::Unreachable { .. }),
        "{second:?}"
    );
}
