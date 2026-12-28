//! Accounts, photos and Excel.
use super::{App, Out, Session, bad, db_err, repo, resource, write};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::{SaltString, rand_core::OsRng}};
use axum::{Extension, Json, body::Bytes, extract::{Path, State}, http::{StatusCode, header}, response::IntoResponse};
use base64::{Engine, engine::general_purpose::STANDARD};
use calamine::{Reader, open_workbook_auto_from_rs};
use serde::Deserialize;
use serde_json::{Value as J, json};
use std::collections::HashMap;
use uuid::Uuid;

pub fn hash(pw: &str) -> Result<String, (StatusCode, String)> {
    if !(12..=128).contains(&pw.len()) { return Err(bad("Password needs 12 to 128 characters")); }
    Argon2::default().hash_password(pw.as_bytes(), &SaltString::generate(&mut OsRng)).map(|h| h.to_string()).map_err(|_| bad("Hashing failed"))
}
pub fn verify(pw: &str, h: &str) -> bool {
    PasswordHash::new(h).is_ok_and(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok())
}
fn revoke(a: &App, user: &str) { a.tokens.lock().unwrap().retain(|_, s| s.user != user); }

#[derive(Deserialize)] pub struct NewUser { username: String, password: String, role: String }
pub async fn users(State(a): State<App>) -> Out {
    Ok(Json(J::Array(repo::query(&a.db, "SELECT id, username, role FROM users ORDER BY username", vec![]).await.map_err(db_err)?)))
}
pub async fn add_user(State(a): State<App>, Json(u): Json<NewUser>) -> Out {
    let name = u.username.trim().to_lowercase();
    if name.is_empty() || name.len() > 50 || !["admin", "staff"].contains(&u.role.as_str()) { return Err(bad("Invalid user or role")); }
    let v = vec![Uuid::now_v7().to_string().into(), name.into(), hash(&u.password)?.into(), u.role.into()];
    repo::exec(&a.db, "INSERT INTO users (id, username, password_hash, role) VALUES (?,?,?,?)", v).await.map_err(db_err)?;
    Ok(Json(json!({})))
}
pub async fn delete_user(State(a): State<App>, Extension(me): Extension<Session>, Path(id): Path<String>) -> Out {
    if me.user == id { return Err(bad("You cannot delete yourself")); }
    repo::delete(&a.db, "users", &id).await.map_err(db_err)?;
    revoke(&a, &id);
    Ok(Json(json!({})))
}
#[derive(Deserialize)] pub struct Reset { new: String }
pub async fn reset(State(a): State<App>, Path(id): Path<String>, Json(r): Json<Reset>) -> Out {
    repo::exec(&a.db, "UPDATE users SET password_hash=? WHERE id=?", vec![hash(&r.new)?.into(), id.clone().into()]).await.map_err(db_err)?;
    revoke(&a, &id);
    Ok(Json(json!({})))
}
#[derive(Deserialize)] pub struct Change { old: String, new: String }
pub async fn change(State(a): State<App>, Extension(me): Extension<Session>, Json(c): Json<Change>) -> Out {
    let rows = repo::query(&a.db, "SELECT password_hash FROM users WHERE id=?", vec![me.user.clone().into()]).await.map_err(db_err)?;
    let old = rows.first().and_then(|r| r["password_hash"].as_str()).unwrap_or("");
    if !verify(&c.old, old) { return Err(bad("Current password is wrong")); }
    reset(State(a), Path(me.user), Json(Reset { new: c.new })).await
}

fn mime(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) { Some("image/jpeg") } else if b.starts_with(b"\x89PNG\r\n\x1a\n") { Some("image/png") } else { None }
}
pub async fn put_photo(State(a): State<App>, Path(id): Path<Uuid>, b: Bytes) -> Out {
    let m = mime(&b).filter(|_| b.len() <= 2 * 1024 * 1024).ok_or(bad("JPG or PNG up to 2 MB"))?;
    let data = format!("data:{m};base64,{}", STANDARD.encode(&b));
    repo::exec(&a.db, "INSERT INTO patient_photos (id, data) VALUES (?,?) ON CONFLICT (id) DO UPDATE SET data=excluded.data", vec![id.to_string().into(), data.into()]).await.map_err(db_err)?;
    Ok(Json(json!({})))
}
pub async fn get_photo(State(a): State<App>, Path(id): Path<Uuid>) -> Out {
    let rows = repo::query(&a.db, "SELECT data FROM patient_photos WHERE id=?", vec![id.to_string().into()]).await.map_err(db_err)?;
    rows.into_iter().next().map(Json).ok_or((StatusCode::NOT_FOUND, "No photo".into()))
}
pub async fn export(State(a): State<App>, Path(n): Path<String>) -> Result<impl IntoResponse, (StatusCode, String)> {
    let r = resource(&n)?;
    let fail = |_| bad("Export failed");
    let mut book = rust_xlsxwriter::Workbook::new();
    let sheet = book.add_worksheet();
    for (c, f) in r.fields.iter().enumerate() { sheet.write_string(0, c as u16, *f).map_err(fail)?; }
    let mut row = 1u32;
    for page in 0.. {
        let rows = repo::list(&a.db, r, "", page).await.map_err(db_err)?;
        if rows.is_empty() { break; }
        for x in rows {
            for (c, f) in r.fields.iter().enumerate() {
                let v = x[*f].as_str().map(String::from).unwrap_or_else(|| x[*f].to_string());
                let v = if *f == "date" { v.split('-').rev().collect::<Vec<_>>().join("-") } else { v };
                sheet.write_string(row, c as u16, v).map_err(fail)?;
            }
            row += 1;
        }
    }
    let bytes = book.save_to_buffer().map_err(fail)?;
    Ok(([(header::CONTENT_TYPE, "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")], bytes))
}
pub async fn import(State(a): State<App>, Path(n): Path<String>, b: Bytes) -> Out {
    let r = resource(&n)?;
    if !["patients", "services"].contains(&r.name) { return Err(bad("Import supports patients and services")); }
    let mut book = open_workbook_auto_from_rs(std::io::Cursor::new(b.to_vec())).map_err(|_| bad("Not an Excel file"))?;
    let range = book.worksheet_range_at(0).and_then(Result::ok).ok_or(bad("No sheet"))?;
    if range.height() > 5001 { return Err(bad("Limit is 5000 rows")); }
    let (mut added, mut skipped) = (0, Vec::new());
    for (i, row) in range.rows().enumerate().skip(1) {
        let body: HashMap<String, String> = r.fields.iter().zip(row).map(|(f, c)| (f.to_string(), c.to_string())).collect();
        match write(&a, r.name, Uuid::now_v7().to_string(), body, true).await { Ok(_) => added += 1, Err(_) => skipped.push(i + 1) }
    }
    Ok(Json(json!({ "added": added, "skipped_rows": skipped })))
}
