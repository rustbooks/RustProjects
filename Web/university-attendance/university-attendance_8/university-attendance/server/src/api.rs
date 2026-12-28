//! HTTP layer: authentication, authorization and use cases.
use crate::{data::*, domain::*, workflow, records::{self, balance, holidays, log, open, panel, set_joined, set_profile}};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::{SaltString, rand_core::OsRng}};
use axum::{Json, Router, extract::{ConnectInfo, FromRequestParts, State}, http::{HeaderMap, StatusCode, header, request::Parts}, response::IntoResponse, routing::{get, post}};
use chrono::{DateTime, FixedOffset, Utc};
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, IntoActiveModel, QueryFilter, QueryOrder, QuerySelect, Set};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, sync::Arc};
use tokio::sync::Mutex;
use uuid::Uuid;

static HASHING: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);
static DUMMY: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub struct App { pub db: DatabaseConnection, pub campus: Campus, pub secure: bool, pub networks: Vec<String>, pub off: String, pub attempts: Mutex<HashMap<String, (u32, i64)>>, pub writes: Mutex<()> }
type S = State<Arc<App>>;
pub struct Fail(StatusCode, String);
impl IntoResponse for Fail { fn into_response(self) -> axum::response::Response { (self.0, self.1).into_response() } }
impl From<DbErr> for Fail { fn from(e: DbErr) -> Self { eprintln!("database: {e}"); Fail(StatusCode::INTERNAL_SERVER_ERROR, "Server error".into()) } }
pub fn bad(m: &str) -> Fail { Fail(StatusCode::BAD_REQUEST, m.into()) }
pub fn deny() -> Fail { Fail(StatusCode::FORBIDDEN, "Not allowed".into()) }
pub type R<T> = Result<T, Fail>;
pub fn ok() -> R<Json<Value>> { Ok(Json(json!({}))) }

fn digest(t: &str) -> String { Sha256::digest(t.as_bytes()).iter().map(|b| format!("{b:02x}")).collect() }
pub fn ist(ts: i64, f: &str) -> String {
    DateTime::from_timestamp(ts, 0).filter(|_| ts != 0).map_or(String::new(), |d| d.with_timezone(&FixedOffset::east_opt(19800).unwrap()).format(f).to_string())
}
pub fn today() -> String { ist(Utc::now().timestamp(), "%Y-%m-%d") }

fn hash(password: &str) -> R<String> {
    if password.len() > 128 { return Err(bad("Password is too long.")); }
    if password.len() < 12 { return Err(bad("Password needs at least 12 characters.")); }
    Ok(Argon2::default().hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng)).map_err(|_| bad("Invalid password"))?.to_string())
}
fn verify(stored: &str, password: &str) -> bool { PasswordHash::new(stored).is_ok_and(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok()) }
pub async fn departments(db: &DatabaseConnection) -> R<HashMap<Uuid, String>> { Ok(member::Entity::find().all(db).await?.into_iter().map(|m| (m.id, m.department)).collect()) }
pub fn is_staff(u: &user::Model) -> bool { u.role == "admin" || u.role == "hr" }
/// Whether `u` oversees `owner`: HR and admin all, a HOD one department, a Dean a comma list or "*".
pub fn may_decide(u: &user::Model, owner: Uuid, d: &HashMap<Uuid, String>) -> bool {
    let (mine, theirs) = (d.get(&u.id).map_or("", |s| s), d.get(&owner).map_or("", |s| s));
    owner != u.id && match u.role.as_str() {
        "admin" | "hr" => true,
        "hod" => !mine.is_empty() && mine == theirs,
        "dean" => mine.split(',').map(str::trim).any(|x| x == "*" || x == theirs && !x.is_empty()),
        _ => false,
    }
}
pub async fn set_department(db: &DatabaseConnection, id: Uuid, name: &str) -> R<()> {
    let m = member::ActiveModel { id: Set(id), department: Set(name.trim().to_lowercase()) };
    if member::Entity::find_by_id(id).one(db).await?.is_some() { m.update(db).await?; } else { m.insert(db).await?; }
    Ok(())
}

async fn require_change(db: &DatabaseConnection, id: Uuid) -> R<()> {
    pw_flag::Entity::delete_by_id(id).exec(db).await?;
    pw_flag::ActiveModel { id: Set(id), since: Set(Utc::now().timestamp()) }.insert(db).await?;
    Ok(())
}
async fn must_change(db: &DatabaseConnection, id: Uuid) -> R<bool> { Ok(pw_flag::Entity::find_by_id(id).one(db).await?.is_some()) }

pub async fn create_user(db: &DatabaseConnection, name: &str, email: &str, password: &str, role: &str) -> R<Uuid> {
    if !["employee", "hod", "dean", "hr", "admin"].contains(&role) || !email.contains('@') || name.trim().is_empty() { return Err(bad("Check name, email and role.")); }
    let hash = hash(password)?;
    let id = Uuid::now_v7();
    user::ActiveModel { id: Set(id), email: Set(email.trim().to_lowercase()), name: Set(name.trim().into()), role: Set(role.into()), password: Set(hash) }
        .insert(db).await.map_err(|_| bad("That email is already registered."))?;
    require_change(db, id).await?;
    Ok(id)
}

pub struct Me(pub user::Model, pub String);
impl FromRequestParts<Arc<App>> for Me {
    type Rejection = Fail;
    async fn from_request_parts(p: &mut Parts, app: &Arc<App>) -> R<Self> {
        let no = || Fail(StatusCode::UNAUTHORIZED, "Sign in to continue".into());
        let token = p.headers.get(header::COOKIE).and_then(|v| v.to_str().ok())
            .and_then(|c| c.split("; ").find_map(|x| x.strip_prefix("sid="))).map(digest).ok_or_else(no)?;
        let s = session::Entity::find().filter(session::Column::Token.eq(&token)).one(&app.db).await?.filter(|s| s.expires > Utc::now().timestamp()).ok_or_else(no)?;
        let u = user::Entity::find_by_id(s.user_id).one(&app.db).await?.filter(|u| u.role != "disabled").ok_or_else(no)?;
        if !matches!(p.uri.path(), "/api/password" | "/api/logout" | "/api/dashboard") && must_change(&app.db, u.id).await? {
            return Err(Fail(StatusCode::FORBIDDEN, "Change your password first.".into()));
        }
        Ok(Me(u, token))
    }
}

#[derive(Deserialize, Default)] #[serde(default)] struct Login { email: String, password: String, code: String }
async fn login(State(app): S, Json(l): Json<Login>) -> R<impl IntoResponse> {
    let email = l.email.trim().to_lowercase();
    let now = Utc::now().timestamp();
    if email.len() > 254 || l.password.len() > 128 { return Err(Fail(StatusCode::UNAUTHORIZED, "Wrong email or password".into())); }
    {
        let mut a = app.attempts.lock().await;
        a.retain(|_, v| now - v.1 < 900);
        let e = a.entry(email.clone()).or_insert((0, now));
        if e.0 >= 5 { return Err(Fail(StatusCode::TOO_MANY_REQUESTS, "Too many attempts. Try again in 15 minutes.".into())); }
        e.0 += 1;
    }
    let user = user::Entity::find().filter(user::Column::Email.eq(&email)).one(&app.db).await?;
    let user = user.filter(|u| u.role != "disabled");
    let stored = match &user { Some(u) => u.password.clone(), None => DUMMY.get_or_init(|| hash("no-such-user-password").unwrap_or_default()).clone() };
    let slot = HASHING.acquire().await;
    let password = l.password;
    let good = tokio::task::spawn_blocking(move || verify(&stored, &password)).await.unwrap_or(false);
    drop(slot);
    let user = user.filter(|_| good)
        .ok_or_else(|| Fail(StatusCode::UNAUTHORIZED, "Wrong email or password".into()))?;
    if let Some(t) = totp::Entity::find_by_id(user.id).one(&app.db).await?.filter(|t| t.enabled) {
        let step = check_totp(&t.secret, &l.code, now, t.last_step).ok_or_else(|| Fail(StatusCode::UNAUTHORIZED, "Enter the current 6-digit code from your authenticator app.".into()))?;
        let mut t = t.into_active_model(); t.last_step = Set(step); t.update(&app.db).await?;
    }
    app.attempts.lock().await.remove(&email);
    session::Entity::delete_many().filter(session::Column::Expires.lt(now)).exec(&app.db).await?;
    let token = Uuid::new_v4().simple().to_string();
    session::ActiveModel { id: Set(Uuid::now_v7()), token: Set(digest(&token)), user_id: Set(user.id), expires: Set(now + 28800) }.insert(&app.db).await?;
    let secure = if app.secure { "; Secure" } else { "" };
    Ok(([(header::SET_COOKIE, format!("sid={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=28800{secure}"))], Json(json!({}))))
}

async fn logout(State(app): S, Me(_, token): Me) -> R<Json<Value>> {
    session::Entity::delete_many().filter(session::Column::Token.eq(token)).exec(&app.db).await?;
    ok()
}

async fn dashboard(State(app): S, Me(u, _): Me) -> R<Json<Value>> {
    if must_change(&app.db, u.id).await? { return Ok(Json(json!({"must_change": true, "name": u.name}))); }
    let day = today();
    let att = attendance::Entity::find().filter(attendance::Column::Key.eq(format!("{}:{day}", u.id))).one(&app.db).await?;
    let depts = departments(&app.db).await?;
    let history: Vec<String> = attendance::Entity::find().filter(attendance::Column::UserId.eq(u.id)).order_by_desc(attendance::Column::Day).limit(31).all(&app.db).await?
        .iter().map(|a| format!("{}: in {}, out {}", a.day, ist(a.check_in, "%H:%M"), ist(a.check_out, "%H:%M"))).collect();
    let staff: Vec<Vec<String>> = if is_staff(&u) {
        user::Entity::find().all(&app.db).await?.iter().map(|x| vec![x.name.clone(), x.email.clone(), x.role.clone(), depts.get(&x.id).cloned().unwrap_or_default()]).collect()
    } else { vec![] };
    let records = panel(&app, &u).await?;
    Ok(Json(json!({"records": records, "history": history, "staff": staff, "name": u.name, "role": u.role, "day": day,
        "in": att.as_ref().map_or(String::new(), |a| ist(a.check_in, "%H:%M")), "out": att.as_ref().map_or(String::new(), |a| ist(a.check_out, "%H:%M")),
        "two_step": totp::Entity::find_by_id(u.id).one(&app.db).await?.is_some_and(|t| t.enabled)})))
}

#[derive(Deserialize)] struct Punch { lat: f64, lon: f64, accuracy: f64 }
async fn punch(State(app): S, Me(u, _): Me, ConnectInfo(peer): ConnectInfo<std::net::SocketAddr>, headers: HeaderMap, Json(p): Json<Punch>) -> R<Json<Value>> {
    // Behind a proxy on this machine, the client is the address the proxy appended.
    let forwarded = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()).and_then(|v| v.rsplit(',').next()).and_then(|v| v.trim().parse().ok());
    let ip = if peer.ip().is_loopback() { forwarded.unwrap_or(peer.ip()) } else { peer.ip() };
    if !app.networks.is_empty() && !app.networks.iter().any(|n| in_network(ip, n)) { log(&app.db, u.id, format!("refused punch from {ip}")).await?; return Err(bad("Connect to the campus network to record attendance.")); }
    records::verify_location(&app, u.id, p.lat, p.lon, p.accuracy).await?;
    let _guard = app.writes.lock().await;
    let (day, now) = (today(), Utc::now().timestamp());
    let key = format!("{}:{day}", u.id);
    match attendance::Entity::find().filter(attendance::Column::Key.eq(&key)).one(&app.db).await? {
        None => { attendance::ActiveModel { id: Set(Uuid::now_v7()), key: Set(key), user_id: Set(u.id), day: Set(day), check_in: Set(now), check_out: Set(0) }.insert(&app.db).await?; }
        Some(a) if a.check_out == 0 => {
            if now - a.check_in < 60 { return Err(bad("You have just checked in.")); }
            let mut a = a.into_active_model(); a.check_out = Set(now); a.update(&app.db).await?;
        }
        Some(_) => return Err(bad("You have already checked out today.")),
    }
    ok()
}

#[derive(Deserialize, Default)] #[serde(default)] struct Apply { kind: String, from: String, to: String, reason: String, #[serde(default)] substitute: String }
async fn apply(State(app): S, Me(u, _): Me, Json(a): Json<Apply>) -> R<Json<Value>> {
    let days = leave_days(&a.from, &a.to).map_err(bad)?;
    let kind = rule::Entity::find().filter(rule::Column::Kind.eq(&a.kind)).one(&app.db).await?.ok_or_else(|| bad("Choose a leave type."))?;
    if a.reason.trim().is_empty() || a.reason.len() > 500 { return Err(bad("Give a reason (up to 500 characters).")); }
    let _guard = app.writes.lock().await;
    let old = leave::Entity::find().filter(leave::Column::UserId.eq(u.id)).filter(leave::Column::Status.is_in(ACTIVE)).all(&app.db).await?;
    if old.iter().any(|l| l.from_day <= a.to && l.to_day >= a.from) { return Err(bad("These dates overlap another leave.")); }
    open(&app.db, &a.from, &a.to).await?;
    let free = holidays(&app.db).await?;
    let start: chrono::NaiveDate = a.from.parse().map_err(|_| bad("Enter valid dates."))?;
    let days = start.iter_days().take(days as usize).filter(|d| kind.count_off || !(free.contains_key(&d.to_string()) || app.off.contains(&chrono::Datelike::weekday(d).to_string()))).count() as i64;
    if days == 0 { return Err(bad("These dates have no working days.")); }
    if balance(&app.db, u.id, &kind, &a.from[..4]).await? < days { return Err(bad("Not enough leave balance.")); }
    log(&app.db, u.id, format!("applied {} leave {} to {}", a.kind, a.from, a.to)).await?;
    leave::ActiveModel { id: Set(Uuid::now_v7()), user_id: Set(u.id), kind: Set(a.kind), from_day: Set(a.from), to_day: Set(a.to), days: Set(days), reason: Set(if a.substitute.trim().is_empty() { a.reason } else { format!("{} (substitute: {})", a.reason, a.substitute.trim()) }), status: Set("pending".into()), decided_by: Set(Uuid::nil()) }.insert(&app.db).await?;
    ok()
}

#[derive(Deserialize, Default)] #[serde(default)] struct NewUser { name: String, email: String, password: String, role: String, #[serde(default)] department: String, #[serde(default)] joined: String, #[serde(default)] category: String, #[serde(default)] designation: String }
async fn add_user(State(app): S, Me(u, _): Me, Json(n): Json<NewUser>) -> R<Json<Value>> {
    if !is_staff(&u) || (u.role != "admin" && n.role == "admin") { return Err(deny()); }
    let id = create_user(&app.db, &n.name, &n.email, &n.password, &n.role).await?;
    set_department(&app.db, id, &n.department).await?;
    set_joined(&app.db, id, &n.joined).await?;
    set_profile(&app.db, id, &n.category, &n.designation).await?;
    log(&app.db, u.id, format!("added {} as {}", n.email, n.role)).await?;
    ok()
}

#[derive(Deserialize, Default)] #[serde(default)] struct Edit { email: String, #[serde(default)] role: String, #[serde(default)] department: String, #[serde(default)] password: String, #[serde(default)] joined: String, #[serde(default)] category: String, #[serde(default)] designation: String }
async fn edit_user(State(app): S, Me(u, _): Me, Json(e): Json<Edit>) -> R<Json<Value>> {
    if !is_staff(&u) { return Err(deny()); }
    let x = user::Entity::find().filter(user::Column::Email.eq(e.email.trim().to_lowercase())).one(&app.db).await?.ok_or_else(|| bad("No employee with that email."))?;
    if x.id == u.id { return Err(bad("Ask another admin to change your account.")); }
    if !["", "employee", "hod", "dean", "hr", "admin", "disabled"].contains(&e.role.as_str()) { return Err(bad("Unknown role.")); }
    if u.role != "admin" && (x.role == "admin" || e.role == "admin") { return Err(deny()); }
    let id = x.id;
    let mut m = x.into_active_model();
    if !e.password.is_empty() { m.password = Set(hash(&e.password)?); }
    if !e.role.is_empty() { m.role = Set(e.role.clone()); }
    if m.is_changed() { m.update(&app.db).await?; }
    if !e.password.is_empty() { require_change(&app.db, id).await?; totp::Entity::delete_by_id(id).exec(&app.db).await?; }
    if !e.department.trim().is_empty() { set_department(&app.db, id, &e.department).await?; }
    set_joined(&app.db, id, &e.joined).await?;
    set_profile(&app.db, id, &e.category, &e.designation).await?;
    log(&app.db, u.id, format!("edited {} (role {}, department {})", e.email, e.role, e.department)).await?;
    if !e.password.is_empty() || e.role == "disabled" { session::Entity::delete_many().filter(session::Column::UserId.eq(id)).exec(&app.db).await?; }
    ok()
}

#[derive(Deserialize, Default)] #[serde(default)] struct Change { current: String, new: String }
async fn password(State(app): S, Me(u, token): Me, Json(c): Json<Change>) -> R<Json<Value>> {
    if !verify(&u.password, &c.current) { return Err(bad("Current password is wrong.")); }
    if c.new == c.current { return Err(bad("Choose a different password.")); }
    let id = u.id;
    let mut m = u.into_active_model();
    m.password = Set(hash(&c.new)?);
    m.update(&app.db).await?;
    pw_flag::Entity::delete_by_id(id).exec(&app.db).await?;
    session::Entity::delete_many().filter(session::Column::UserId.eq(id)).filter(session::Column::Token.ne(token)).exec(&app.db).await?;
    ok()
}

pub fn routes(app: Arc<App>) -> Router {
    Router::new().route("/api/login", post(login)).route("/api/logout", post(logout)).route("/api/dashboard", get(dashboard))
        .route("/api/punch", post(punch)).route("/api/leaves", post(apply)).route("/api/leaves/{id}", post(workflow::decide)).route("/api/leaves/{id}/revoke", post(workflow::revoke)).route("/api/lectures", post(workflow::add_lecture)).route("/api/lectures/{id}", post(workflow::decide_lecture))
        .route("/api/manage/attendance", post(workflow::upload)).route("/api/2fa/setup", post(workflow::two_step_setup)).route("/api/2fa", post(workflow::two_step_toggle))
        .route("/api/users", post(add_user)).route("/api/users/update", post(edit_user))
        .route("/api/password", post(password)).route("/api/report/{month}", get(records::report))
        .route("/api/month/{month}", get(records::month)).route("/api/summary/{month}", get(records::summary))
        .route("/api/correction", post(records::correct)).route("/api/correction/{id}", post(records::decide_fix))
        .route("/api/leaves/{id}/cancel", post(records::cancel)).route("/api/manage/{what}", post(records::manage)).with_state(app)
}
