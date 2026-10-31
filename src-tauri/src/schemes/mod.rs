pub mod logo;
pub mod schematic;
pub mod shot;
pub mod world;

use tauri::{http::Request, UriSchemeResponder, Wry};

pub fn register(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
    builder
        .register_asynchronous_uri_scheme_protocol(logo::SCHEME, |context, request, responder| {
            logo::serve(context.app_handle().clone(), request, responder)
        })
        .register_asynchronous_uri_scheme_protocol(shot::SCHEME, |context, request, responder| {
            shot::serve(context.app_handle().clone(), request, responder)
        })
        .register_asynchronous_uri_scheme_protocol(world::SCHEME, |context, request, responder| {
            world::serve(context.app_handle().clone(), request, responder)
        })
        .register_asynchronous_uri_scheme_protocol(
            schematic::SCHEME,
            |context, request, responder| {
                schematic::serve(context.app_handle().clone(), request, responder)
            },
        )
}

pub fn answer(
    responder: UriSchemeResponder,
    response: Result<tauri::http::Response<Vec<u8>>, tauri::http::Error>,
    what: &str,
) {
    match response {
        Ok(response) => responder.respond(response),
        Err(error) => log::warn!("could not answer a {what} request: {error}"),
    }
}

pub type SchemeRequest = Request<Vec<u8>>;
