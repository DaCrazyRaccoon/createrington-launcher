use launcher_install::{ContentItem, InstanceId, Instances};
use tauri::{
    http::{header, Response, StatusCode, Uri},
    AppHandle, Manager, UriSchemeResponder, Url,
};

use super::{answer, SchemeRequest};

pub(crate) const SCHEME: &str = "logo";
const BASE_URL: &str = if cfg!(windows) {
    "http://logo.localhost/"
} else {
    "logo://localhost/"
};
const CACHE_CONTROL: &str = "private, max-age=3600";

pub(crate) fn url(instance: &InstanceId, item: &ContentItem) -> Option<String> {
    let entry = item.logo.as_deref()?;
    let params = [
        ("instance", instance.to_string()),
        ("path", item.entry.path.clone()),
        ("entry", entry.to_owned()),
    ];
    Url::parse_with_params(BASE_URL, &params)
        .ok()
        .map(String::from)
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
        answer(responder, response, "logo");
    });
}

async fn bytes(app: &AppHandle, uri: &Uri) -> Result<(Vec<u8>, &'static str), StatusCode> {
    let url = Url::parse(&uri.to_string()).map_err(|_| StatusCode::BAD_REQUEST)?;
    let mut instance = None;
    let mut path = None;
    let mut entry = None;
    for (key, value) in url.query_pairs() {
        match &*key {
            "instance" => instance = Some(value.into_owned()),
            "path" => path = Some(value.into_owned()),
            "entry" => entry = Some(value.into_owned()),
            _ => {}
        }
    }
    let (Some(instance), Some(path), Some(entry)) = (instance, path, entry) else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let id: InstanceId = instance.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let found = app
        .state::<Instances>()
        .find(&id)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;
    found.usable().map_err(|_| StatusCode::NOT_FOUND)?;
    match launcher_install::logo(found.folder(), &path, &entry).await {
        Ok(Some(logo)) => Ok(logo),
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(error) => {
            log::debug!("no logo for {path}: {error}");
            Err(StatusCode::NOT_FOUND)
        }
    }
}
