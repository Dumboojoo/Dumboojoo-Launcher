//! Serves the stored pictures to the interface as `artwork://localhost/<name>`.
//!
//! The interface only knows file names, never paths. Pictures that are not in the
//! library yet are at `artwork://localhost/pick/<id>`, the picture and font of the active
//! theme at `artwork://localhost/theme/…`.

use std::fs;

use tauri::{
    Manager, Runtime, UriSchemeContext, UriSchemeResponder,
    http::{Request, Response, StatusCode, header},
};

use crate::state::AppState;

pub const SCHEME: &str = "artwork";

pub fn handle<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let name = request.uri().path().trim_start_matches('/');
        let picture = app.try_state::<AppState>().and_then(|state| {
            if let Some(id) = name.strip_prefix("pick/") {
                let bytes = state.picks.preview(id)?;
                let mime = image::guess_format(&bytes).ok()?.to_mime_type();
                return Some((bytes, mime));
            }
            if let Some(asset) = name.strip_prefix("theme/") {
                let asset = state.mods.asset(asset)?;
                return Some((asset.read()?, asset.mime));
            }
            let (path, mime) = state.images().resolve(name)?;
            Some((fs::read(path).ok()?, mime))
        });
        responder.respond(response(picture));
    });
}

fn response(picture: Option<(Vec<u8>, &'static str)>) -> Response<Vec<u8>> {
    let mut response = Response::new(Vec::new());
    let Some((bytes, mime)) = picture else {
        *response.status_mut() = StatusCode::NOT_FOUND;
        return response;
    };
    *response.body_mut() = bytes;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, header::HeaderValue::from_static(mime));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    // Browsers only load fonts from elsewhere if that place agrees. Everything here is
    // for the pages of the app, and no other page is ever open.
    if mime.starts_with("font/") {
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            header::HeaderValue::from_static("*"),
        );
    }
    // A changed picture always gets a new name.
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("private, max-age=31536000, immutable"),
    );
    response
}
