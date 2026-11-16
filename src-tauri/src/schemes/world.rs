use launcher_install::{InstanceId, Instances};
use launcher_saves::{Saves, SavesFailureKind};
use tauri::{
    http::{header, Response, StatusCode, Uri},
    AppHandle, Manager, UriSchemeResponder, Url,
};

use super::{answer, SchemeRequest};

pub(crate) const SCHEME: &str = "world";
const BASE_URL: &str = if cfg!(windows) {
    "http://world.localhost/"
} else {
    "world://localhost/"
};
const CACHE_CONTROL: &str = "private, max-age=31536000, immutable";

pub(crate) fn icon_url(instance: &InstanceId, folder: &str, at: u64) -> String {
    let params = [
        ("instance", instance.to_string()),
        ("folder", folder.to_owned()),
        ("at", at.to_string()),
    ];
    Url::parse_with_params(BASE_URL, &params)
        .map(String::from)
        .unwrap_or_default()
}

pub(crate) fn serve(app: AppHandle, request: SchemeRequest, responder: UriSchemeResponder) {
    tauri::async_runtime::spawn(async move {
        let response = match bytes(&app, request.uri()).await {
            Ok(bytes) => Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "image/png")
                .header(header::CACHE_CONTROL, CACHE_CONTROL)
                .body(bytes),
            Err(status) => Response::builder().status(status).body(Vec::new()),
        };
        answer(responder, response, "world icon");
    });
}

async fn bytes(app: &AppHandle, uri: &Uri) -> Result<Vec<u8>, StatusCode> {
    let url = Url::parse(&uri.to_string()).map_err(|_| StatusCode::BAD_REQUEST)?;
    let mut instance = None;
    let mut folder = None;
    for (key, value) in url.query_pairs() {
        match &*key {
            "instance" => instance = Some(value.into_owned()),
            "folder" => folder = Some(value.into_owned()),
            _ => {}
        }
    }
    let (Some(instance), Some(folder)) = (instance, folder) else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let id: InstanceId = instance.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let found = app
        .state::<Instances>()
        .find(&id)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;
    app.state::<Saves>()
        .icon(&found, &folder)
        .await
        .map_err(|error| {
            log::debug!("no icon of the world {folder}: {error}");
            match error.kind() {
                SavesFailureKind::UnknownWorld => StatusCode::NOT_FOUND,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            }
        })
}
