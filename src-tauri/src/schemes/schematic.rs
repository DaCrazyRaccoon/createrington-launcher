use launcher_install::{InstanceId, Instances};
use launcher_schematics::{Schematic, Schematics, SchematicsFailureKind};
use tauri::{
    http::{header, Response, StatusCode, Uri},
    AppHandle, Manager, UriSchemeResponder, Url,
};

use super::{answer, SchemeRequest};

pub(crate) const SCHEME: &str = "schematic";
const BASE_URL: &str = if cfg!(windows) {
    "http://schematic.localhost/"
} else {
    "schematic://localhost/"
};
const CACHE_CONTROL: &str = "private, max-age=31536000, immutable";
const THUMBNAIL: &str = "thumbnail";
const ATLAS: &str = "atlas";

pub(crate) fn thumbnail_url(instance: &InstanceId, schematic: &Schematic) -> String {
    let params = [
        ("instance", instance.to_string()),
        ("kind", THUMBNAIL.to_owned()),
        ("file", schematic.file.clone()),
        (
            "at",
            format!("{}-{}", schematic.modified_at, schematic.bytes),
        ),
    ];
    Url::parse_with_params(BASE_URL, &params)
        .map(String::from)
        .unwrap_or_default()
}

pub(crate) fn atlas_url(instance: &InstanceId, key: &str) -> String {
    let params = [
        ("instance", instance.to_string()),
        ("kind", ATLAS.to_owned()),
        ("key", key.to_owned()),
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
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                .body(bytes),
            Err(status) => Response::builder().status(status).body(Vec::new()),
        };
        answer(responder, response, "schematic picture");
    });
}

async fn bytes(app: &AppHandle, uri: &Uri) -> Result<Vec<u8>, StatusCode> {
    let url = Url::parse(&uri.to_string()).map_err(|_| StatusCode::BAD_REQUEST)?;
    let mut instance = None;
    let mut kind = None;
    let mut file = None;
    let mut key = None;
    for (name, value) in url.query_pairs() {
        match &*name {
            "instance" => instance = Some(value.into_owned()),
            "kind" => kind = Some(value.into_owned()),
            "file" => file = Some(value.into_owned()),
            "key" => key = Some(value.into_owned()),
            _ => {}
        }
    }
    let (Some(instance), Some(kind)) = (instance, kind) else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let id: InstanceId = instance.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let found = app
        .state::<Instances>()
        .find(&id)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;
    let schematics = app.state::<Schematics>();
    let picture = match (kind.as_str(), file, key) {
        (THUMBNAIL, Some(file), _) => schematics.thumbnail(&found, &file).await,
        (ATLAS, _, Some(key)) => schematics.atlas(&key).await,
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    match picture {
        Ok(Some(bytes)) => Ok(bytes),
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(error) => {
            log::debug!("no {kind} for the schematic request: {error}");
            Err(match error.kind() {
                SchematicsFailureKind::UnknownSchematic => StatusCode::NOT_FOUND,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            })
        }
    }
}
