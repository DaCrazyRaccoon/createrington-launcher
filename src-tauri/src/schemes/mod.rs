pub(crate) mod logo;
pub(crate) mod schematic;
pub(crate) mod shot;
pub(crate) mod world;

use std::{collections::HashMap, future::Future};

use launcher_install::{Instance, InstanceId, Instances};
use tauri::{
    http::{header, Request, Response, StatusCode, Uri},
    AppHandle, Manager, UriSchemeResponder, Url, Wry,
};

const INSTANCE: &str = "instance";
const KEPT_FOR_GOOD: &str = "private, max-age=31536000, immutable";
pub(crate) const PNG: &str = "image/png";

type SchemeRequest = Request<Vec<u8>>;

pub(crate) fn register(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
    builder
        .register_asynchronous_uri_scheme_protocol(logo::SCHEME, |context, request, responder| {
            serve(
                context.app_handle(),
                request,
                responder,
                logo::SCHEME,
                logo::picture,
            )
        })
        .register_asynchronous_uri_scheme_protocol(shot::SCHEME, |context, request, responder| {
            serve(
                context.app_handle(),
                request,
                responder,
                shot::SCHEME,
                shot::picture,
            )
        })
        .register_asynchronous_uri_scheme_protocol(world::SCHEME, |context, request, responder| {
            serve(
                context.app_handle(),
                request,
                responder,
                world::SCHEME,
                world::picture,
            )
        })
        .register_asynchronous_uri_scheme_protocol(
            schematic::SCHEME,
            |context, request, responder| {
                serve(
                    context.app_handle(),
                    request,
                    responder,
                    schematic::SCHEME,
                    schematic::picture,
                )
            },
        )
}

pub(crate) struct Picture {
    bytes: Vec<u8>,
    media_type: &'static str,
    cache_control: &'static str,
    any_origin: bool,
}

impl Picture {
    pub(crate) fn new(bytes: Vec<u8>, media_type: &'static str) -> Self {
        Self {
            bytes,
            media_type,
            cache_control: KEPT_FOR_GOOD,
            any_origin: false,
        }
    }

    pub(crate) fn cached(mut self, cache_control: &'static str) -> Self {
        self.cache_control = cache_control;
        self
    }

    pub(crate) fn for_any_origin(mut self) -> Self {
        self.any_origin = true;
        self
    }
}

pub(crate) struct Params(HashMap<String, String>);

impl Params {
    fn of(uri: &Uri) -> Result<Self, StatusCode> {
        let url = Url::parse(&uri.to_string()).map_err(|_| StatusCode::BAD_REQUEST)?;
        Ok(Self(url.query_pairs().into_owned().collect()))
    }

    pub(crate) fn take(&mut self, name: &str) -> Result<String, StatusCode> {
        self.0.remove(name).ok_or(StatusCode::BAD_REQUEST)
    }

    pub(crate) fn instance(&mut self) -> Result<InstanceId, StatusCode> {
        let id = self.take(INSTANCE)?;
        id.parse().map_err(|_| StatusCode::BAD_REQUEST)
    }
}

pub(crate) fn url(scheme: &str, instance: &InstanceId, params: &[(&str, &str)]) -> String {
    let base = match cfg!(windows) {
        true => format!("http://{scheme}.localhost/"),
        false => format!("{scheme}://localhost/"),
    };
    let instance = instance.to_string();
    let params = [(INSTANCE, instance.as_str())]
        .into_iter()
        .chain(params.iter().copied());
    Url::parse_with_params(&base, params)
        .map(String::from)
        .unwrap_or_default()
}

pub(crate) async fn instance_of(app: &AppHandle, id: &InstanceId) -> Result<Instance, StatusCode> {
    let instances = app.state::<Instances>();
    instances.find(id).await.map_err(|_| StatusCode::NOT_FOUND)
}

fn respond(responder: UriSchemeResponder, scheme: &str, picture: Result<Picture, StatusCode>) {
    let response = match picture {
        Ok(picture) => {
            let response = Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, picture.media_type)
                .header(header::CACHE_CONTROL, picture.cache_control);
            match picture.any_origin {
                true => response.header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
                false => response,
            }
            .body(picture.bytes)
        }
        Err(status) => Response::builder().status(status).body(Vec::new()),
    };
    match response {
        Ok(response) => responder.respond(response),
        Err(error) => log::warn!("could not answer a {scheme} request: {error}"),
    }
}

fn serve<Answer>(
    app: &AppHandle,
    request: SchemeRequest,
    responder: UriSchemeResponder,
    scheme: &'static str,
    picture: fn(AppHandle, Params) -> Answer,
) where
    Answer: Future<Output = Result<Picture, StatusCode>> + Send + 'static,
{
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let picture = match Params::of(request.uri()) {
            Ok(params) => picture(app, params).await,
            Err(status) => Err(status),
        };
        respond(responder, scheme, picture);
    });
}

#[cfg(test)]
pub(crate) fn asked(url: &str) -> Params {
    Params::of(&url.parse().unwrap()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_url_names_its_scheme_and_carries_every_value_as_it_was() {
        let instance: InstanceId = "a b&c".parse().unwrap();
        let built = url("world", &instance, &[("folder", "New World (1) ?#=é")]);
        assert!(
            built.starts_with("http://world.localhost/?")
                || built.starts_with("world://localhost/?"),
            "{built}"
        );
        let mut params = asked(&built);
        assert_eq!(params.instance().unwrap(), instance);
        assert_eq!(params.take("folder").unwrap(), "New World (1) ?#=é");
        assert_eq!(params.take("folder"), Err(StatusCode::BAD_REQUEST));
    }

    #[test]
    fn a_request_without_an_instance_is_a_bad_request() {
        let mut params = asked("http://world.localhost/?folder=New+World");
        assert_eq!(params.instance(), Err(StatusCode::BAD_REQUEST));
    }
}
