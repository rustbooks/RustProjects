//! Serves the embedded web UI.
use axum::{http::{StatusCode, Uri, header}, response::{IntoResponse, Response}};

#[derive(rust_embed::RustEmbed)]
#[folder = "../target/dx/ui/release/web/public"]
struct Ui;

pub async fn serve(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path.starts_with("api/") { return StatusCode::NOT_FOUND.into_response(); }
    let (name, file) = match Ui::get(path) { Some(f) => (path, Some(f)), None => ("index.html", Ui::get("index.html")) };
    match file {
        Some(f) => {
            let mime = if name.ends_with(".wasm") { "application/wasm".to_string() } else { f.metadata.mimetype().to_string() };
            ([(header::CONTENT_TYPE, mime)], f.data).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
