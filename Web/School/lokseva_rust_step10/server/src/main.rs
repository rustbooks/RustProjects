mod academic;
mod activity;
mod attendance;
mod auth;
mod db;
mod master;
use axum::{http::StatusCode, routing::{get, post}, Router};
use std::sync::Arc;
#[cfg(feature = "embed")]
use axum::{http::{header, Uri}, response::{IntoResponse, Response}};

#[derive(Clone)]
pub struct App { db: sea_orm::DatabaseConnection, setup_lock: Arc<tokio::sync::Mutex<()>> }

/// The built UI is compiled into the executable.
#[cfg(feature = "embed")]
#[derive(rust_embed::RustEmbed)]
#[folder = "../target/dx/ui/release/web/public"]
struct Assets;

#[cfg(feature = "embed")]
async fn assets(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path.starts_with("api/") { return StatusCode::NOT_FOUND.into_response(); }
    let name = if Assets::get(path).is_some() { path } else { "index.html" };
    match Assets::get(name) {
        Some(f) => ([(header::CONTENT_TYPE, f.metadata.mimetype().to_string())], f.data.into_owned()).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(not(feature = "embed"))]
async fn assets() -> StatusCode { StatusCode::NOT_FOUND }

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::from_filename(".env").ok();
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://lokseva.db?mode=rwc".into());
    let app = App { db: db::connect(&url).await?, setup_lock: Default::default() };
    master::migrate(&app.db).await?;
    academic::migrate(&app.db).await?;
    attendance::migrate(&app.db).await?;
    activity::migrate(&app.db).await?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [command, username] = args.as_slice() {
        if command == "reset-password" {
            println!("Type the new password (10 or more characters) and press Enter:");
            let mut password = String::new();
            std::io::stdin().read_line(&mut password)?;
            auth::recover(&app, username, password.trim_end_matches(['\r', '\n'])).await?;
            println!("Password changed.");
            return Ok(());
        }
    }
    let router = Router::new()
        .route("/api/v1/setup", post(auth::setup))
        .route("/api/v1/login", post(auth::login))
        .route("/api/v1/logout", post(auth::logout))
        .route("/api/v1/me", get(auth::me))
        .route("/api/v1/users", get(auth::list_users).post(auth::create_user))
        .route("/api/v1/users/{id}", axum::routing::put(auth::edit_user).delete(auth::delete_user))
        .route("/api/v1/users/{id}/password", post(auth::reset_password))
        .route("/api/v1/password", post(auth::change_password))
        .route("/api/v1/m/{key}", get(master::list).post(master::add))
        .route("/api/v1/m/{key}/{id}", axum::routing::put(master::edit).delete(master::remove))
        .route("/api/v1/export/{key}", get(master::export))
        .route("/api/v1/import/{key}", post(master::import))
        .route("/api/v1/file/{id}/{kind}", get(master::get_file).put(master::put_file))
        .route("/api/v1/students", get(academic::students))
        .route("/api/v1/report", get(academic::report))
        .route("/api/v1/move", post(academic::move_students))
        .route("/api/v1/lc", get(academic::list).post(academic::generate))
        .route("/api/v1/lc/{id}", get(academic::view).delete(academic::delete))
        .route("/api/v1/lc/{id}/print", post(academic::print))
        .route("/api/v1/lc/{id}/reset", post(academic::reset))
        .route("/api/v1/bonafide", get(academic::bonafide_list).post(academic::bonafide_generate))
        .route("/api/v1/bonafide/{id}", get(academic::bonafide_view).delete(academic::bonafide_delete))
        .route("/api/v1/idcards", get(academic::id_cards))
        .route("/api/v1/backup", get(academic::backup))
        .route("/api/v1/rollno", post(academic::set_rollnos))
        .route("/api/v1/classlist", get(academic::class_list))
        .route("/api/v1/brand", get(academic::brand))
        .route("/api/v1/logo", get(academic::logo).put(academic::put_logo))
        .route("/api/v1/attendance", get(attendance::day).post(attendance::save))
        .route("/api/v1/register", get(attendance::register))
        .route("/api/v1/register.xlsx", get(attendance::export))
        .route("/api/v1/eligible", get(academic::eligible_students))
        .route("/api/v1/awards", get(academic::awards).post(academic::award))
        .route("/api/v1/awards.xlsx", get(academic::awards_export))
        .route("/api/v1/awards/{id}", axum::routing::delete(academic::award_delete))
        .route("/api/v1/activity", get(activity::list))
        .route_layer(axum::middleware::from_fn_with_state(app.clone(), activity::record))
        .fallback(assets)
        .with_state(app);
    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
    println!("Lokseva running at http://{addr}");
    axum::serve(tokio::net::TcpListener::bind(&addr).await?, router).await?;
    Ok(())
}
