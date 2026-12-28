//! REST API v1. Bearer tokens (no cookies, so no CSRF).
mod repo;
mod extra;
#[cfg(feature = "embed")]
mod web;
use axum::{Json, Router, extract::{DefaultBodyLimit, Path, Query, Request, State}, http::{HeaderValue, Method, StatusCode, header}, middleware::{self, Next}, response::Response, routing::{get, post, put}};
use serde::Deserialize;
use tower_http::set_header::SetResponseHeaderLayer;
use serde_json::{Value as J, json};
use std::{collections::HashMap, env, sync::{Arc, Mutex}, time::{Duration, Instant}};
use uuid::Uuid;

#[derive(Clone)]
struct Session { user: String, role: String, seen: Instant }
#[derive(Clone)]
struct App { db: sea_orm::DatabaseConnection, tokens: Arc<Mutex<HashMap<String, Session>>>, fails: Arc<Mutex<(u32, Instant)>> }
type Out = Result<Json<J>, (StatusCode, String)>;
fn bad(m: impl Into<String>) -> (StatusCode, String) { (StatusCode::BAD_REQUEST, m.into()) }
fn db_err(e: sea_orm::DbErr) -> (StatusCode, String) {
    eprintln!("db: {e}");
    (StatusCode::CONFLICT, "Not saved: duplicate value, or record is in use".into())
}
fn resource(n: &str) -> Result<&'static shared::Resource, (StatusCode, String)> {
    shared::RESOURCES.iter().find(|r| r.name == n).ok_or((StatusCode::NOT_FOUND, "Not found".into()))
}

#[derive(Deserialize)] struct Login { username: String, password: String }
async fn login(State(a): State<App>, Json(f): Json<Login>) -> Out {
    {
        let mut x = a.fails.lock().unwrap();
        if x.1.elapsed() > Duration::from_secs(60) { *x = (0, Instant::now()); }
        if x.0 >= 10 { return Err((StatusCode::TOO_MANY_REQUESTS, "Wait a minute".into())); }
        x.0 += 1;
    }
    let rows = repo::query(&a.db, "SELECT id, password_hash, role FROM users WHERE username=?", vec![f.username.trim().to_lowercase().into()]).await.map_err(db_err)?;
    let row = rows.into_iter().next().unwrap_or_default();
    let hash = row["password_hash"].as_str().unwrap_or("").to_string();
    let ok = tokio::task::spawn_blocking(move || extra::verify(&f.password, &hash)).await.unwrap_or(false);
    if !ok { return Err((StatusCode::UNAUTHORIZED, "Wrong username or password".into())); }
    let t = Uuid::new_v4().to_string();
    let s = Session { user: row["id"].as_str().unwrap_or("").into(), role: row["role"].as_str().unwrap_or("").into(), seen: Instant::now() };
    let role = s.role.clone();
    a.tokens.lock().unwrap().insert(digest(&t), s);
    Ok(Json(json!({ "token": t, "role": role })))
}
fn digest(t: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(t.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}
fn bearer(req: &Request) -> Option<String> {
    req.headers().get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ").map(String::from)
}
async fn auth(State(a): State<App>, mut req: Request, next: Next) -> Result<Response, StatusCode> {
    let t = bearer(&req).ok_or(StatusCode::UNAUTHORIZED)?;
    let session = {
        let mut m = a.tokens.lock().unwrap();
        m.retain(|_, s| s.seen.elapsed() < Duration::from_secs(1800));
        let s = m.get_mut(&digest(&t)).ok_or(StatusCode::UNAUTHORIZED)?;
        s.seen = Instant::now();
        s.clone()
    };
    let p = req.uri().path();
    if session.role != "admin" && (req.method() == Method::DELETE || p.starts_with("/users") || p.starts_with("/import")
        || (req.method() != Method::GET && (p.starts_with("/services") || p.starts_with("/doctors")))) {
        return Err(StatusCode::FORBIDDEN);
    }
    req.extensions_mut().insert(session);
    Ok(next.run(req).await)
}
async fn logout(State(a): State<App>, req: Request) -> StatusCode {
    if let Some(t) = bearer(&req) { a.tokens.lock().unwrap().remove(&digest(&t)); }
    StatusCode::NO_CONTENT
}
#[derive(Deserialize)] struct Find { #[serde(default)] q: String, #[serde(default)] page: u32 }
async fn list(State(a): State<App>, Path(n): Path<String>, Query(f): Query<Find>) -> Out {
    Ok(Json(J::Array(repo::list(&a.db, resource(&n)?, &f.q, f.page).await.map_err(db_err)?)))
}
async fn write(a: &App, n: &str, id: String, mut body: HashMap<String, String>, new: bool) -> Out {
    let r = resource(n)?;
    // Bill numbers are set by the server only.
    if r.name == "bills" {
        let no = if new { "AUTO".to_string() } else {
            let rows = repo::query(&a.db, "SELECT bill_no FROM bills WHERE id=?", vec![id.clone().into()]).await.map_err(db_err)?;
            rows.first().and_then(|x| x["bill_no"].as_str()).ok_or((StatusCode::NOT_FOUND, "Not found".to_string()))?.to_string()
        };
        body.insert("bill_no".into(), no);
    }
    let mut data = Vec::new();
    for &f in r.fields {
        let v = body.get(f).map(|s| s.trim()).unwrap_or("");
        shared::validate(f, v).map_err(bad)?;
        data.push((f, v.into()));
    }
    if r.name == "bills" {
        // An edited bill keeps the price already charged for services that were on it.
        let old: Vec<J> = if new { Vec::new() } else {
            let rows = repo::query(&a.db, "SELECT items FROM bills WHERE id=?", vec![id.clone().into()]).await.map_err(db_err)?;
            rows.first().and_then(|r| r["items"].as_str()).and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default()
        };
        let get = |k: &str| body.get(k).map(|s| s.trim()).unwrap_or("");
        let (mut lines, mut items) = (Vec::new(), Vec::new());
        for part in get("items").split(',') {
            let (sid, qty) = part.split_once(':').ok_or(bad("Invalid items"))?;
            let qty: i64 = qty.parse().map_err(|_| bad("Invalid quantity"))?;
            let (name, price) = repo::service(&a.db, sid).await.map_err(db_err)?.ok_or(bad("Unknown service"))?;
            let price = old.iter().find(|o| o["id"] == sid).and_then(|o| o["price_paise"].as_i64()).unwrap_or(price);
            lines.push((price, qty));
            items.push(json!({ "id": sid, "name": name, "qty": qty, "price_paise": price }));
        }
        let value = get("discount_value").parse().map_err(|_| bad("Invalid discount"))?;
        let (sub, total) = shared::bill_total(&lines, get("discount_type"), value).ok_or(bad("Invalid quantity or discount"))?;
        let patient = repo::patient_name(&a.db, get("patient_id")).await.map_err(db_err)?.ok_or(bad("Unknown patient"))?;
        for d in data.iter_mut().filter(|d| d.0 == "items") { d.1 = J::Array(items.clone()).to_string().into(); }
        data.extend([("patient_name", patient.into()), ("subtotal_paise", sub.into()), ("total_paise", total.into())]);
    }
    if r.name == "bills" && new {
        let kind = body.get("bill_type").map(String::as_str).unwrap_or("");
        for (field, key, prefix, wanted) in [("bill_no", "bill", "B", true), ("opd_no", "opd", "OPD", kind == "OPD"), ("ipd_no", "ipd", "IPD", kind == "IPD")] {
            let blank = field == "bill_no" || body.get(field).is_none_or(|v| v.trim().is_empty());
            if wanted && blank {
                let no = format!("{prefix}-{:06}", repo::next_no(&a.db, key).await.map_err(db_err)?);
                for d in data.iter_mut().filter(|d| d.0 == field) { d.1 = no.clone().into(); }
            }
        }
    }
    if !repo::save(&a.db, r.name, &id, data, new).await.map_err(db_err)? { return Err((StatusCode::NOT_FOUND, "Not found".into())); }
    Ok(Json(json!({ "id": id })))
}
async fn create(State(a): State<App>, Path(n): Path<String>, Json(b): Json<HashMap<String, String>>) -> Out {
    write(&a, &n, Uuid::now_v7().to_string(), b, true).await
}
async fn update(State(a): State<App>, Path((n, id)): Path<(String, Uuid)>, Json(b): Json<HashMap<String, String>>) -> Out {
    write(&a, &n, id.to_string(), b, false).await
}
async fn remove(State(a): State<App>, Path((n, id)): Path<(String, Uuid)>) -> Out {
    let r = resource(&n)?;
    if !repo::delete(&a.db, r.name, &id.to_string()).await.map_err(db_err)? { return Err((StatusCode::NOT_FOUND, "Not found".into())); }
    Ok(Json(json!({})))
}
async fn stats(State(a): State<App>) -> Out {
    Ok(Json(J::Array(repo::stats(&a.db).await.map_err(db_err)?)))
}
async fn next_bill(State(a): State<App>) -> Out {
    Ok(Json(json!({ "bill_no": format!("B-{:06}", repo::peek_no(&a.db, "bill").await.map_err(db_err)?) })))
}
#[derive(Deserialize)] struct Range { from: String, to: String }
async fn report(State(a): State<App>, Query(r): Query<Range>) -> Out {
    Ok(Json(J::Array(repo::report(&a.db, &r.from, &r.to).await.map_err(db_err)?)))
}

fn header_layer(name: header::HeaderName, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::overriding(name, HeaderValue::from_static(value))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The single-file build keeps its settings and database beside the executable.
    #[cfg(feature = "embed")]
    if let Some(dir) = env::current_exe()?.parent() {
        env::set_current_dir(dir)?;
        if !std::path::Path::new(".env").exists() {
            std::fs::write(".env", "DATABASE_URL=sqlite://clinic.db?mode=rwc\nBIND=127.0.0.1:3000\n")?;
        }
    }
    dotenvy::dotenv().ok();
    let var = |k: &str, d: &str| env::var(k).unwrap_or_else(|_| d.into());
    let app = App { db: repo::connect(&var("DATABASE_URL", "sqlite://clinic.db?mode=rwc")).await?, tokens: Default::default(), fails: Arc::new(Mutex::new((0, Instant::now()))) };
    if repo::query(&app.db, "SELECT id FROM users LIMIT 1", vec![]).await?.is_empty() {
        let mut pw = var("ADMIN_PASSWORD", "");
        // First run: ask, and do not write the password to disk.
        let hash = loop {
            if pw.is_empty() { pw = rpassword::prompt_password("Choose an admin password (12+ characters): ")?; }
            match extra::hash(&pw) { Ok(h) => break h, Err(e) => { println!("{}", e.1); pw.clear(); } }
        };
        repo::exec(&app.db, "INSERT INTO users (id, username, password_hash, role) VALUES (?,'admin',?,'admin')", vec![Uuid::new_v4().to_string().into(), hash.into()]).await?;
    }
    let cors = tower_http::cors::CorsLayer::new()
        .allow_origin(var("UI_ORIGIN", "http://127.0.0.1:8080").parse::<HeaderValue>()?)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE]);
    let private = Router::new()
        .route("/reports", get(report)).route("/stats", get(stats)).route("/next-bill", get(next_bill)).route("/logout", post(logout))
        .route("/users", get(extra::users).post(extra::add_user)).route("/users/{id}", put(extra::reset).delete(extra::delete_user))
        .route("/password", post(extra::change))
        .route("/patients/{id}/photo", get(extra::get_photo).put(extra::put_photo).layer(DefaultBodyLimit::max(3 * 1024 * 1024)))
        .route("/export/{res}", get(extra::export))
        .route("/import/{res}", post(extra::import).layer(DefaultBodyLimit::max(3 * 1024 * 1024)))
        .route("/{res}", get(list).post(create)).route("/{res}/{id}", put(update).delete(remove))
        .route_layer(middleware::from_fn_with_state(app.clone(), auth));
    let router = Router::new()
        .nest("/api/v1", private.route("/login", post(login)))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .layer(tower::limit::ConcurrencyLimitLayer::new(100))
        .layer(header_layer(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(header_layer(header::X_FRAME_OPTIONS, "DENY"))
        .layer(header_layer(header::CACHE_CONTROL, "no-store"))
        .layer(cors)
        .with_state(app);
    #[cfg(feature = "embed")]
    let router = router.fallback(web::serve)
        .layer(header_layer(header::CONTENT_SECURITY_POLICY, "frame-ancestors 'none'"))
        .layer(header_layer(header::X_CONTENT_TYPE_OPTIONS, "nosniff"));
    let bind = var("BIND", "127.0.0.1:3000");
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    let url = format!("http://{}", bind.replace("0.0.0.0", "127.0.0.1"));
    println!("ClinicBill is running at {url}  (close this window to stop)");
    #[cfg(all(feature = "embed", windows))]
    let _ = std::process::Command::new("cmd").args(["/c", "start", "", &url]).spawn();
    axum::serve(listener, router)
        .with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; })
        .await?;
    Ok(())
}
