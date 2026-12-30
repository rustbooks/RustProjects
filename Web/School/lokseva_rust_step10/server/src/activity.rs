//! Who did what: every successful change is recorded.
use axum::{extract::{Request, State}, http::{HeaderMap, Method}, middleware::Next, response::Response, Json};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, DbErr, Statement, Value};
use shared::*;
use crate::{auth::{current, internal, Error}, master::{role, rows_of}, App};

pub async fn migrate(db: &DatabaseConnection) -> Result<(), DbErr> {
    db.execute_unprepared("CREATE TABLE IF NOT EXISTS activity (id INTEGER PRIMARY KEY AUTOINCREMENT, at TEXT NOT NULL, username TEXT NOT NULL, action TEXT NOT NULL)").await?;
    Ok(())
}

async fn write(app: &App, username: String, action: String) {
    let q = Statement::from_sql_and_values(DbBackend::Sqlite, "INSERT INTO activity (at, username, action) VALUES (strftime('%d-%m-%Y %H:%M', 'now', 'localtime'), ?, ?)", [Value::from(username), Value::from(action)]);
    // The change itself has already been saved, so a logging failure is only reported.
    if let Err(e) = app.db.execute_raw(q).await { eprintln!("activity log: {e}"); }
}

/// Plain wording for a request. Passwords and record contents are never logged.
fn describe(method: &Method, path: &str) -> Option<String> {
    let parts: Vec<&str> = path.trim_start_matches("/api/v1/").split('/').collect();
    let verb = match *method { Method::POST => "Added", Method::PUT => "Changed", Method::DELETE => "Deleted", _ => return None };
    let title = |key: &str| master(key).map(|m| m.title).unwrap_or("list");
    Some(match parts.as_slice() {
        ["login"] | ["logout"] => return None,
        ["setup"] => "Created the first administrator".into(),
        ["m", key, ..] => format!("{verb} record in {}", title(key)),
        ["import", key] => format!("Imported Excel into {}", title(key)),
        ["file", ..] => "Uploaded a photo or document".into(),
        ["logo"] => "Changed the school logo".into(),
        ["password"] => "Changed own password".into(),
        ["users"] => "Added a user".into(),
        ["users", _, "password"] => "Reset a user's password".into(),
        ["users", _] => format!("{verb} a user"),
        ["move"] => "Promoted, repeated or demoted students".into(),
        ["rollno"] => "Saved roll numbers".into(),
        ["attendance"] => "Saved attendance".into(),
        ["lc"] => "Generated leaving certificates".into(),
        ["lc", _, "print"] => "Issued a leaving certificate print".into(),
        ["lc", _, "reset"] => "Reset a leaving certificate print count".into(),
        ["lc", _] => "Deleted a leaving certificate".into(),
        ["bonafide"] => "Generated bonafide certificates".into(),
        ["bonafide", _] => "Deleted a bonafide certificate".into(),
        ["awards"] => "Gave a scholarship".into(),
        ["awards", _] => "Deleted a scholarship entry".into(),
        _ => format!("{verb}: {}", parts.join("/")),
    })
}

/// Name of the record a request refers to, looked up before it can be deleted.
async fn subject(app: &App, path: &str) -> String {
    let parts: Vec<&str> = path.trim_start_matches("/api/v1/").split('/').collect();
    let (key, id) = match parts.as_slice() { ["m", key, id] => (*key, *id), ["file", id, _] => ("primary", *id), _ => return String::new() };
    let Ok(rows) = rows_of(&app.db, key).await else { return String::new() };
    let Some(r) = rows.iter().find(|r| r["id"] == id) else { return String::new() };
    ["prn", "empid", "name", "lname", "fname"].iter().filter_map(|k| r.get(*k)).filter(|v| !v.is_empty()).cloned().collect::<Vec<_>>().join(" ")
}

pub async fn record(State(app): State<App>, request: Request, next: Next) -> Response {
    let (method, path) = (request.method().clone(), request.uri().path().to_string());
    let Some(mut action) = describe(&method, &path) else { return next.run(request).await };
    let username = current(&app, request.headers()).await.map(|u| u.username).unwrap_or_default();
    let name = subject(&app, &path).await;
    if !name.is_empty() { action = format!("{action}: {name}"); }
    let response = next.run(request).await;
    if response.status().is_success() { write(&app, username, action).await; }
    response
}

pub async fn list(State(app): State<App>, h: HeaderMap) -> Result<Json<Vec<Row>>, Error> {
    role(&app, &h, &[Role::Admin]).await?;
    let found = app.db.query_all_raw(Statement::from_string(DbBackend::Sqlite, "SELECT id, at, username, action FROM activity ORDER BY id DESC LIMIT 500")).await.map_err(internal)?;
    let mut out = Vec::new();
    for r in found {
        let mut row = Row::from([("id".into(), r.try_get::<i64>("", "id").map_err(internal)?.to_string())]);
        for k in ["at", "username", "action"] { row.insert(k.into(), r.try_get("", k).map_err(internal)?); }
        out.push(row);
    }
    Ok(Json(out))
}
