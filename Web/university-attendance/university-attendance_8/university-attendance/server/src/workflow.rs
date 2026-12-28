//! Multi-level approval, guest lectures, attendance upload and two-step login.
use crate::{api::*, data::*, domain::*, records::*};
use axum::{Json, extract::{Path, State}};
use chrono::Utc;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, QueryOrder, Set};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;
type S = State<Arc<App>>;

fn can_act(u: &user::Model, owner: Uuid, level: usize, d: &HashMap<Uuid, String>) -> bool {
    u.id != owner && (u.role == "admin" || u.role == CHAIN[level] && may_decide(u, owner, d))
}
pub async fn approved_once(db: &sea_orm::DatabaseConnection, id: Uuid) -> R<bool> {
    Ok(approval::Entity::find().filter(approval::Column::LeaveId.eq(id)).filter(approval::Column::Action.eq("approved")).one(db).await?.is_some())
}
/// Approval tasks for this user, and this user's own requests with their history.
pub async fn leave_views(app: &App, u: &user::Model, d: &HashMap<Uuid, String>) -> R<(Vec<Value>, Vec<[String; 2]>)> {
    let users: HashMap<Uuid, user::Model> = user::Entity::find().all(&app.db).await?.into_iter().map(|x| (x.id, x)).collect();
    let stages: HashMap<Uuid, i64> = stage::Entity::find().all(&app.db).await?.into_iter().map(|s| (s.id, s.level)).collect();
    let notes = approval::Entity::find().order_by_asc(approval::Column::Id).all(&app.db).await?;
    let (mut tasks, mut mine) = (vec![], vec![]);
    for l in leave::Entity::find().order_by_desc(leave::Column::FromDay).all(&app.db).await? {
        let Some(owner) = users.get(&l.user_id) else { continue };
        let level = stages.get(&l.id).map_or(first_stage(&owner.role), |x| *x as usize).min(2);
        let revoking = l.status == "revoke requested";
        let waiting = revoking || l.status == "pending" || l.status == "hold";
        let history: String = notes.iter().filter(|n| n.leave_id == l.id).map(|n| format!(" | {} {} by {}: {}", n.level.to_uppercase(), n.action, users.get(&n.actor).map_or("?", |a| &a.name), n.comment)).collect();
        let text = format!("{} leave, {} to {} ({} days): {}{}{history}", l.kind, l.from_day, l.to_day, l.days, l.reason, if waiting { format!(" [with {}]", CHAIN[level].to_uppercase()) } else { String::new() });
        if waiting && can_act(u, l.user_id, level, d) {
            let buttons = if revoking { json!([["Approve", {"action": "approve"}], ["Unapprove", {"action": "unapprove"}]]) }
                else { json!([["Approve", {"action": "approve"}], ["Unapprove", {"action": "unapprove"}], ["Hold", {"action": "hold"}], ["Return", {"action": "return"}]]) };
            let note = if !revoking { "" } else if l.from_day <= today() { "REVOCATION (leave already started), " } else { "REVOCATION, " };
            tasks.push(json!({"text": format!("{note}{}: {text}", owner.name), "url": format!("/api/leaves/{}", l.id), "comment": true, "buttons": buttons}));
        }
        if l.user_id == u.id { mine.push([text, l.status]); }
    }
    Ok((tasks, mine))
}

#[derive(Deserialize)] pub struct Action { action: String, #[serde(default)] comment: String }
pub async fn decide(State(app): S, Me(u, _): Me, Path(id): Path<String>, Json(a): Json<Action>) -> R<Json<Value>> {
    let id = Uuid::parse_str(&id).map_err(|_| bad("Unknown request"))?;
    let _g = app.writes.lock().await;
    let l = leave::Entity::find_by_id(id).one(&app.db).await?.ok_or_else(|| bad("Unknown request"))?;
    let owner = user::Entity::find_by_id(l.user_id).one(&app.db).await?.ok_or_else(deny)?;
    let old = stage::Entity::find_by_id(id).one(&app.db).await?;
    let level = old.as_ref().map_or(first_stage(&owner.role), |s| s.level as usize).min(2);
    let revoking = l.status == "revoke requested";
    if !(revoking || l.status == "pending" || l.status == "hold") || !can_act(&u, l.user_id, level, &departments(&app.db).await?) { return Err(deny()); }
    let comment = a.comment.trim().to_string();
    if comment.len() > 500 || a.action != "approve" && comment.is_empty() { return Err(bad("Add a comment (up to 500 characters).")); }
    let last = level >= 2 || u.role == "admin";
    let by = if u.role == "admin" { "admin" } else { CHAIN[level] };
    let (status, next, done) = match a.action.as_str() {
        "approve" if revoking && !last => ("revoke requested", level + 1, "approved revocation"),
        "approve" if revoking => ("revoked", level, "approved revocation"),
        "unapprove" if revoking => ("approved", level, "refused revocation"),
        _ if revoking => return Err(bad("Approve or unapprove a revocation.")),
        "approve" if !last => ("pending", level + 1, "approved"),
        "approve" => ("approved", level, "approved"),
        "unapprove" => ("unapproved", level, "unapproved"),
        "hold" => ("hold", level, "put on hold"),
        "return" => ("returned", level, "returned"),
        _ => return Err(bad("Unknown action.")),
    };
    open(&app.db, &l.from_day, &l.to_day).await?;
    let m = stage::ActiveModel { id: Set(id), level: Set(next as i64) };
    if old.is_some() { m.update(&app.db).await?; } else { m.insert(&app.db).await?; }
    approval::ActiveModel { id: Set(Uuid::now_v7()), leave_id: Set(id), actor: Set(u.id), level: Set(by.into()), action: Set(done.into()), comment: Set(comment) }.insert(&app.db).await?;
    log(&app.db, u.id, format!("leave of {} {done} at {}", owner.email, CHAIN[level])).await?;
    let mut l = l.into_active_model();
    l.status = Set(status.into());
    l.update(&app.db).await?;
    ok()
}

#[derive(Deserialize)] pub struct Reason { #[serde(default)] comment: String }
/// The employee asks for an approved, not yet started leave to be revoked; the approval chain decides.
pub async fn revoke(State(app): S, Me(u, _): Me, Path(id): Path<String>, Json(r): Json<Reason>) -> R<Json<Value>> {
    let id = Uuid::parse_str(&id).map_err(|_| bad("Unknown request"))?;
    let _g = app.writes.lock().await;
    let l = leave::Entity::find_by_id(id).one(&app.db).await?.filter(|l| l.user_id == u.id).ok_or_else(deny)?;
    // Partly approved leave is not granted yet, so revoking it takes effect at once.
    let partly = (l.status == "pending" || l.status == "hold") && approved_once(&app.db, id).await?;
    if !(partly || l.status == "approved" && l.from_day > today()) { return Err(bad("Only approved leave that has not started can be revoked.")); }
    let comment = r.comment.trim().to_string();
    if comment.is_empty() || comment.len() > 500 { return Err(bad("Give a reason (up to 500 characters).")); }
    open(&app.db, &l.from_day, &l.to_day).await?;
    let m = stage::ActiveModel { id: Set(id), level: Set(first_stage(&u.role) as i64) };
    if stage::Entity::find_by_id(id).one(&app.db).await?.is_some() { m.update(&app.db).await?; } else { m.insert(&app.db).await?; }
    approval::ActiveModel { id: Set(Uuid::now_v7()), leave_id: Set(id), actor: Set(u.id), level: Set("employee".into()), action: Set(if partly { "revoked" } else { "asked for revocation" }.into()), comment: Set(comment) }.insert(&app.db).await?;
    log(&app.db, u.id, format!("asked to revoke leave {} to {}", l.from_day, l.to_day)).await?;
    let mut l = l.into_active_model();
    l.status = Set(if partly { "revoked" } else { "revoke requested" }.into());
    l.update(&app.db).await?;
    ok()
}

#[derive(Deserialize)] pub struct Lecture { #[serde(default)] day: String, #[serde(default)] subject: String, #[serde(default)] count: String }
pub async fn add_lecture(State(app): S, Me(u, _): Me, Json(l): Json<Lecture>) -> R<Json<Value>> {
    let day: chrono::NaiveDate = l.day.parse().map_err(|_| bad("Enter a valid date."))?;
    let count = l.count.parse::<i64>().ok().filter(|n| (1..=12).contains(n)).ok_or_else(|| bad("Lectures must be 1 to 12."))?;
    if day.to_string() > today() || l.subject.trim().is_empty() || l.subject.len() > 200 { return Err(bad("Check the date and subject.")); }
    open(&app.db, &day.to_string(), &day.to_string()).await?;
    lecture::ActiveModel { id: Set(Uuid::now_v7()), user_id: Set(u.id), day: Set(day.to_string()), subject: Set(l.subject), count: Set(count), status: Set("pending".into()) }.insert(&app.db).await?;
    ok()
}
#[derive(Deserialize)] pub struct Yes { approve: bool }
pub async fn decide_lecture(State(app): S, Me(u, _): Me, Path(id): Path<String>, Json(y): Json<Yes>) -> R<Json<Value>> {
    let id = Uuid::parse_str(&id).map_err(|_| bad("Unknown request"))?;
    let l = lecture::Entity::find_by_id(id).one(&app.db).await?.ok_or_else(deny)?;
    if l.status != "pending" || !may_decide(&u, l.user_id, &departments(&app.db).await?) { return Err(deny()); }
    open(&app.db, &l.day, &l.day).await?;
    log(&app.db, u.id, format!("lecture record {id} decided: {}", y.approve)).await?;
    let mut l = l.into_active_model();
    l.status = Set(if y.approve { "approved" } else { "unapproved" }.into());
    l.update(&app.db).await?;
    ok()
}

#[derive(Deserialize)] pub struct Csv { #[serde(default)] csv: String }
/// Daily rows or raw biometric punches: email,DD-MM-YYYY,HH:MM[,HH:MM]
pub async fn upload(State(app): S, Me(u, _): Me, Json(c): Json<Csv>) -> R<Json<Value>> {
    if !is_staff(&u) { return Err(deny()); }
    let (days, mut failed) = merge_punches(&c.csv);
    let _g = app.writes.lock().await;
    let users: HashMap<String, Uuid> = user::Entity::find().all(&app.db).await?.into_iter().map(|x| (x.email, x.id)).collect();
    let mut done = 0;
    for ((email, day), (t_in, t_out)) in days {
        let Some(who) = users.get(&email).filter(|w| **w != u.id) else { failed.push(format!("{email}: unknown or your own account")); continue };
        if day > today() || open(&app.db, &day, &day).await.is_err() { failed.push(format!("{email} {day}: future or closed")); continue }
        adjustment::ActiveModel { id: Set(Uuid::now_v7()), user_id: Set(*who), day: Set(day), t_in: Set(t_in), t_out: Set(t_out), reason: Set("bulk upload".into()), status: Set("approved".into()), decided_by: Set(u.id) }.insert(&app.db).await?;
        done += 1;
    }
    log(&app.db, u.id, format!("bulk attendance upload: {done} days")).await?;
    if failed.is_empty() { ok() } else { failed.truncate(5); Err(bad(&format!("Saved {done} days. Check: {}", failed.join("; ")))) }
}

pub async fn two_step_setup(State(app): S, Me(u, _): Me) -> R<Json<Value>> {
    if totp::Entity::find_by_id(u.id).one(&app.db).await?.is_some_and(|t| t.enabled) { return Err(bad("Two-step login is already on.")); }
    let key: Vec<u8> = Uuid::new_v4().into_bytes().into_iter().chain(Uuid::new_v4().into_bytes()).take(20).collect();
    totp::Entity::delete_by_id(u.id).exec(&app.db).await?;
    totp::ActiveModel { id: Set(u.id), secret: Set(key.iter().map(|b| format!("{b:02x}")).collect()), enabled: Set(false), last_step: Set(0) }.insert(&app.db).await?;
    Ok(Json(json!({"secret": base32(&key)})))
}
#[derive(Deserialize)] pub struct Code { #[serde(default)] code: String }
/// Turns two-step login on, or off again, after a valid code.
pub async fn two_step_toggle(State(app): S, Me(u, _): Me, Json(c): Json<Code>) -> R<Json<Value>> {
    let t = totp::Entity::find_by_id(u.id).one(&app.db).await?.ok_or_else(|| bad("Set up two-step login first."))?;
    let step = check_totp(&t.secret, &c.code, Utc::now().timestamp(), t.last_step).ok_or_else(|| bad("Wrong or used code."))?;
    log(&app.db, u.id, format!("two-step login {}", if t.enabled { "off" } else { "on" })).await?;
    if t.enabled { totp::Entity::delete_by_id(u.id).exec(&app.db).await?; } else {
        let mut t = t.into_active_model(); t.enabled = Set(true); t.last_step = Set(step); t.update(&app.db).await?;
    }
    ok()
}
