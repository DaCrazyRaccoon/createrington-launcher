use launcher_install::{InstanceId, Instances};
use launcher_screenshots::{Screenshot, Screenshots, ScreenshotsFailureKind};
use tauri::{
    http::{header, Response, StatusCode, Uri},
    AppHandle, Manager, UriSchemeResponder, Url,
};

use super::{answer, SchemeRequest};

pub(crate) const SCHEME: &str = "shot";
const BASE_URL: &str = if cfg!(windows) {
    "http://shot.localhost/"
} else {
    "shot://localhost/"
};
const CACHE_CONTROL: &str = "private, max-age=31536000, immutable";
const THUMBNAIL: &str = "thumbnail";
const ORIGINAL: &str = "original";

pub(crate) fn thumbnail_url(instance: &InstanceId, screenshot: &Screenshot) -> String {
    url(instance, screenshot, THUMBNAIL)
}

pub(crate) fn original_url(instance: &InstanceId, screenshot: &Screenshot) -> String {
    url(instance, screenshot, ORIGINAL)
}

fn url(instance: &InstanceId, screenshot: &Screenshot, size: &str) -> String {
    let params = [
        ("instance", instance.to_string()),
        ("name", screenshot.name.clone()),
        ("size", size.to_owned()),
        (
            "at",
            format!("{}-{}", screenshot.modified_at, screenshot.bytes),
        ),
    ];
    Url::parse_with_params(BASE_URL, &params)
        .map(String::from)
        .unwrap_or_default()
}

pub(crate) fn serve(app: AppHandle, request: SchemeRequest, responder: UriSchemeResponder) {
    tauri::async_runtime::spawn(async move {
        let response = match bytes(&app, request.uri()).await {
            Ok((bytes, media_type)) => Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, media_type)
                .header(header::CACHE_CONTROL, CACHE_CONTROL)
                .body(bytes),
            Err(status) => Response::builder().status(status).body(Vec::new()),
        };
        answer(responder, response, "screenshot");
    });
}

async fn bytes(app: &AppHandle, uri: &Uri) -> Result<(Vec<u8>, &'static str), StatusCode> {
    let url = Url::parse(&uri.to_string()).map_err(|_| StatusCode::BAD_REQUEST)?;
    let mut instance = None;
    let mut name = None;
    let mut size = None;
    for (key, value) in url.query_pairs() {
        match &*key {
            "instance" => instance = Some(value.into_owned()),
            "name" => name = Some(value.into_owned()),
            "size" => size = Some(value.into_owned()),
            _ => {}
        }
    }
    let (Some(instance), Some(name), Some(size)) = (instance, name, size) else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let id: InstanceId = instance.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let found = app
        .state::<Instances>()
        .find(&id)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;
    let screenshots = app.state::<Screenshots>();
    let picture = match size.as_str() {
        THUMBNAIL => screenshots.thumbnail(&found, &name).await,
        ORIGINAL => screenshots.original(&found, &name).await,
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    match picture {
        Ok(picture) => Ok((picture.bytes, picture.media_type)),
        Err(error) => {
            log::debug!("no {size} of the screenshot {name}: {error}");
            Err(match error.kind() {
                ScreenshotsFailureKind::UnknownScreenshot => StatusCode::NOT_FOUND,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            })
        }
    }
}
