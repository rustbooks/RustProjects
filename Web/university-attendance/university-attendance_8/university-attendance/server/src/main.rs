mod api; mod data; mod domain; mod records; mod workflow; mod migration;
use axum::{extract::DefaultBodyLimit, http::{HeaderValue, header}};
use sea_orm::{EntityTrait, PaginatorTrait};
use std::{env, sync::Arc};
use axum::{extract::Request, http::{Method, StatusCode}, middleware::{self, Next}, response::{IntoResponse, Response}};

/// CSRF defence in depth: browsers label requests that come from another origin.
async fn same_origin(req: Request, next: Next) -> Response {
    if req.method() != Method::GET && req.headers().get("sec-fetch-site").is_some_and(|v| v != "same-origin" && v != "none") {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(req).await
}
const CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval' 'unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'";
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if let Err(e) = dotenvy::dotenv() && !e.not_found() { return Err(format!("Cannot read .env: {e}").into()); }
    let need = |k: &str| env::var(k).ok().filter(|v| !v.trim().is_empty()).ok_or(format!("Set {k} in the .env file"));
    let var = |k: &str, d: &str| env::var(k).unwrap_or_else(|_| d.into());
    let num = |k: &str| -> Result<f64, String> { env::var(k).ok().and_then(|v| v.parse().ok()).ok_or(format!("Set a number for {k} in the .env file")) };
    let db = data::connect(&var("DATABASE_URL", "sqlite://payroll.db?mode=rwc")).await?;
    if data::user::Entity::find().count(&db).await? == 0 {
        api::create_user(&db, "Administrator", &need("ADMIN_EMAIL")?, &need("ADMIN_PASSWORD")?, "admin").await
            .map_err(|_| "ADMIN_EMAIL or ADMIN_PASSWORD (12+ characters) is invalid")?;
    }
    let campus = domain::Campus { lat: num("CAMPUS_LAT")?, lon: num("CAMPUS_LON")?, radius_m: num("CAMPUS_RADIUS_M")? };
    let app = Arc::new(api::App { db, campus, secure: var("COOKIE_SECURE", "true") != "false", networks: var("CAMPUS_NETWORKS", "").split(',').filter(|s| !s.trim().is_empty()).map(String::from).collect(), off: var("WEEKLY_OFF", "Sun"), attempts: Default::default(), writes: Default::default() });
    let router = api::routes(app)
        .fallback_service(ServeDir::new(var("STATIC_DIR", "target/dx/web/release/web/public")))
        .layer(DefaultBodyLimit::max(256 * 1024))
        .layer(middleware::from_fn(same_origin))
        .layer(SetResponseHeaderLayer::overriding(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(CSP)))
        .layer(SetResponseHeaderLayer::overriding(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer")))
        .layer(SetResponseHeaderLayer::overriding(header::STRICT_TRANSPORT_SECURITY, HeaderValue::from_static("max-age=31536000")))
        .layer(SetResponseHeaderLayer::overriding(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY")))
        .layer(SetResponseHeaderLayer::overriding(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")));
    let listener = tokio::net::TcpListener::bind(var("BIND", "127.0.0.1:3000")).await?;
    println!("Listening on http://{}", listener.local_addr()?);
    axum::serve(listener, router.into_make_service_with_connect_info::<std::net::SocketAddr>()).with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; }).await?;
    Ok(())
}
