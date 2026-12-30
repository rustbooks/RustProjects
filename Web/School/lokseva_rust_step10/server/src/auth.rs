use argon2::{password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString}, Argon2};
use axum::{extract::{Path, State}, http::{header, HeaderMap, StatusCode}, response::IntoResponse, Json};
use shared::*;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, Set};
use std::time::{SystemTime, UNIX_EPOCH};
use crate::{db::{session, user}, App};

const IDLE: i64 = 30 * 60; // same 30 minute limit as the Django app
pub type Error = (StatusCode, String);

fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }
pub fn internal<E: std::fmt::Display>(e: E) -> Error {
    eprintln!("error: {e}");
    (StatusCode::INTERNAL_SERVER_ERROR, "Server error".into())
}
fn deny() -> Error { (StatusCode::UNAUTHORIZED, "Please log in".into()) }

fn hash(p: &str) -> Result<String, Error> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default().hash_password(p.as_bytes(), &salt).map_err(internal)?.to_string())
}
fn verify(p: &str, h: &str) -> bool {
    PasswordHash::new(h).map(|h| Argon2::default().verify_password(p.as_bytes(), &h).is_ok()).unwrap_or(false)
}
fn token(h: &HeaderMap) -> Option<String> {
    h.get(header::COOKIE)?.to_str().ok()?.split(';')
        .find_map(|c| c.trim().strip_prefix("sid=").map(String::from))
}
fn info(u: &user::Model) -> Result<UserInfo, Error> {
    let role = Role::parse(&u.role).ok_or_else(deny)?;
    Ok(UserInfo { id: u.id.clone(), username: u.username.clone(), role })
}

/// Every protected handler calls this first.
pub async fn current(app: &App, h: &HeaderMap) -> Result<user::Model, Error> {
    let t = token(h).ok_or_else(deny)?;
    let s = session::Entity::find_by_id(t).one(&app.db).await.map_err(internal)?.ok_or_else(deny)?;
    if s.expires_at < now() { return Err(deny()); }
    let user_id = s.user_id.clone();
    let mut active: session::ActiveModel = s.into();
    active.expires_at = Set(now() + IDLE);
    active.update(&app.db).await.map_err(internal)?;
    user::Entity::find_by_id(user_id).one(&app.db).await.map_err(internal)?.ok_or_else(deny)
}

async fn insert_user(app: &App, n: NewUser) -> Result<(), Error> {
    check_password(&n.password).map_err(|m| (StatusCode::BAD_REQUEST, m.to_string()))?;
    let name = n.username.trim().to_string();
    if name.is_empty() { return Err((StatusCode::BAD_REQUEST, "Username is required".into())); }
    user::ActiveModel {
        id: Set(uuid::Uuid::new_v4().to_string()),
        username: Set(name),
        password_hash: Set(hash(&n.password)?),
        role: Set(n.role.as_str().into()),
    }.insert(&app.db).await.map_err(|_| (StatusCode::CONFLICT, "Username already exists".into()))?;
    Ok(())
}

/// First run only: creates the administrator when there are no users.
pub async fn setup(State(app): State<App>, Json(c): Json<Credentials>) -> Result<StatusCode, Error> {
    let _guard = app.setup_lock.lock().await;
    if user::Entity::find().count(&app.db).await.map_err(internal)? > 0 {
        return Err((StatusCode::FORBIDDEN, "Setup already done".into()));
    }
    insert_user(&app, NewUser { username: c.username, password: c.password, role: Role::Admin }).await?;
    Ok(StatusCode::CREATED)
}

pub async fn login(State(app): State<App>, Json(c): Json<Credentials>) -> Result<impl IntoResponse, Error> {
    let bad = || (StatusCode::UNAUTHORIZED, "Invalid username or password".to_string());
    let u = user::Entity::find().filter(user::Column::Username.eq(c.username.trim()))
        .one(&app.db).await.map_err(internal)?.ok_or_else(bad)?;
    if !verify(&c.password, &u.password_hash) { return Err(bad()); }
    let t = uuid::Uuid::new_v4().simple().to_string();
    session::ActiveModel { token: Set(t.clone()), user_id: Set(u.id.clone()), expires_at: Set(now() + IDLE) }
        .insert(&app.db).await.map_err(internal)?;
    let cookie = format!("sid={t}; HttpOnly; SameSite=Strict; Path=/");
    Ok(([(header::SET_COOKIE, cookie)], Json(info(&u)?)))
}

pub async fn me(State(app): State<App>, h: HeaderMap) -> Result<Json<UserInfo>, Error> {
    Ok(Json(info(&current(&app, &h).await?)?))
}

pub async fn logout(State(app): State<App>, h: HeaderMap) -> Result<StatusCode, Error> {
    if let Some(t) = token(&h) {
        session::Entity::delete_by_id(t).exec(&app.db).await.map_err(internal)?;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn create_user(State(app): State<App>, h: HeaderMap, Json(n): Json<NewUser>) -> Result<StatusCode, Error> {
    if current(&app, &h).await?.role != Role::Admin.as_str() {
        return Err((StatusCode::FORBIDDEN, "Administrators only".into()));
    }
    insert_user(&app, n).await?;
    Ok(StatusCode::CREATED)
}

pub async fn change_password(State(app): State<App>, h: HeaderMap, Json(p): Json<PasswordChange>) -> Result<StatusCode, Error> {
    let u = current(&app, &h).await?;
    if !verify(&p.old_password, &u.password_hash) {
        return Err((StatusCode::BAD_REQUEST, "Old password is wrong".into()));
    }
    check_password(&p.new_password).map_err(|m| (StatusCode::BAD_REQUEST, m.to_string()))?;
    let id = u.id.clone();
    let mut active: user::ActiveModel = u.into();
    active.password_hash = Set(hash(&p.new_password)?);
    active.update(&app.db).await.map_err(internal)?;
    session::Entity::delete_many().filter(session::Column::UserId.eq(id)).exec(&app.db).await.map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn admin(app: &App, h: &HeaderMap) -> Result<user::Model, Error> {
    let u = current(app, h).await?;
    if u.role != Role::Admin.as_str() { return Err((StatusCode::FORBIDDEN, "Administrators only".into())); }
    Ok(u)
}
async fn find_user(app: &App, id: String) -> Result<user::Model, Error> {
    user::Entity::find_by_id(id).one(&app.db).await.map_err(internal)?.ok_or((StatusCode::NOT_FOUND, "User not found".into()))
}
async fn end_sessions(app: &App, id: &str) -> Result<(), Error> {
    session::Entity::delete_many().filter(session::Column::UserId.eq(id)).exec(&app.db).await.map_err(internal)?;
    Ok(())
}
async fn set_password(app: &App, u: user::Model, password: &str) -> Result<(), Error> {
    check_password(password).map_err(|m| (StatusCode::BAD_REQUEST, m.to_string()))?;
    let id = u.id.clone();
    let mut active: user::ActiveModel = u.into();
    active.password_hash = Set(hash(password)?);
    active.update(&app.db).await.map_err(internal)?;
    end_sessions(app, &id).await
}

pub async fn list_users(State(app): State<App>, h: HeaderMap) -> Result<Json<Vec<UserInfo>>, Error> {
    admin(&app, &h).await?;
    let mut users = user::Entity::find().all(&app.db).await.map_err(internal)?;
    users.sort_by_key(|u| u.username.to_lowercase());
    Ok(Json(users.iter().filter_map(|u| info(u).ok()).collect()))
}

// An administrator cannot change or remove their own account here, so one administrator always remains.
pub async fn edit_user(State(app): State<App>, h: HeaderMap, Path(id): Path<String>, Json(e): Json<UserEdit>) -> Result<StatusCode, Error> {
    let me = admin(&app, &h).await?;
    let u = find_user(&app, id).await?;
    let name = e.username.trim().to_string();
    if name.is_empty() { return Err((StatusCode::BAD_REQUEST, "Username is required".into())); }
    if u.id == me.id && e.role != Role::Admin { return Err((StatusCode::BAD_REQUEST, "You cannot change your own role".into())); }
    let mut active: user::ActiveModel = u.into();
    active.username = Set(name);
    active.role = Set(e.role.as_str().into());
    active.update(&app.db).await.map_err(|_| (StatusCode::CONFLICT, "Username already exists".into()))?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_user(State(app): State<App>, h: HeaderMap, Path(id): Path<String>) -> Result<StatusCode, Error> {
    if admin(&app, &h).await?.id == id { return Err((StatusCode::BAD_REQUEST, "You cannot remove your own account".into())); }
    find_user(&app, id.clone()).await?;
    end_sessions(&app, &id).await?;
    user::Entity::delete_by_id(id).exec(&app.db).await.map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn reset_password(State(app): State<App>, h: HeaderMap, Path(id): Path<String>, Json(p): Json<PasswordReset>) -> Result<StatusCode, Error> {
    let me = admin(&app, &h).await?;
    if me.id == id { return Err((StatusCode::BAD_REQUEST, "Use Change password for your own account".into())); }
    set_password(&app, find_user(&app, id).await?, &p.password).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Recovery from the command line when the administrator password is forgotten.
pub async fn recover(app: &App, username: &str, password: &str) -> Result<(), String> {
    let u = user::Entity::find().filter(user::Column::Username.eq(username)).one(&app.db).await.map_err(|e| e.to_string())?.ok_or("No such user")?;
    set_password(app, u, password).await.map_err(|e| e.1)
}
