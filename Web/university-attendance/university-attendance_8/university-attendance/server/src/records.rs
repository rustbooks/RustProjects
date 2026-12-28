//! Attendance calendar, corrections, holidays, month closing, leave ledger and audit.
use crate::{api::*, data::*, domain::*};
use axum::{Json, extract::{Path, Query, State}, http::header, response::IntoResponse};
use chrono::{Datelike, NaiveDate, NaiveTime, Utc};
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, QueryFilter, QueryOrder, QuerySelect, Set};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;
type S = State<Arc<App>>;
const CATS: [&str; 9] = ["Present", "Half day", "Missing check-out", "On duty", "Leave", "Unpaid leave", "Holiday", "Weekly off", "Absent"];
const HEAD: [&str; 4] = ["Late", "Early", "Payable days", "Lectures"];
async fn lectures(db: &DatabaseConnection, id: Uuid, month: &str) -> R<String> {
    Ok(lecture::Entity::find().filter(lecture::Column::UserId.eq(id)).filter(lecture::Column::Status.eq("approved")).filter(lecture::Column::Day.starts_with(month)).all(db).await?.iter().map(|l| l.count).sum::<i64>().to_string())
}
type Row = (String, &'static str, String, String, String);

fn date(s: &str) -> R<NaiveDate> { NaiveDate::parse_from_str(s, "%Y-%m-%d").ok().filter(|_| s.len() == 10).ok_or_else(|| bad("Enter a valid date.")) }
fn admin(u: &user::Model) -> R<()> { if is_staff(u) { Ok(()) } else { Err(deny()) } }
fn uid(s: &str) -> R<Uuid> { Uuid::parse_str(s).map_err(|_| bad("Unknown request")) }
pub async fn log(db: &DatabaseConnection, who: Uuid, what: String) -> R<()> {
    audit::ActiveModel { id: Set(Uuid::now_v7()), actor: Set(who), action: Set(what), at: Set(Utc::now().timestamp()) }.insert(db).await?;
    Ok(())
}
pub async fn open(db: &DatabaseConnection, from: &str, to: &str) -> R<()> {
    let hit = closing::Entity::find().filter(closing::Column::Month.gte(&from[..7])).filter(closing::Column::Month.lte(&to[..7])).one(db).await?;
    if hit.is_some() { Err(bad("That month is closed.")) } else { Ok(()) }
}
pub async fn holidays(db: &DatabaseConnection) -> R<HashMap<String, String>> {
    Ok(holiday::Entity::find().all(db).await?.into_iter().map(|h| (h.day, h.name)).collect())
}
/// Joining date set by an admin, else the account creation date (from the UUIDv7).
async fn joined(db: &DatabaseConnection, u: &user::Model) -> R<NaiveDate> {
    if let Some(j) = joining::Entity::find_by_id(u.id).one(db).await? { return date(&j.day); }
    let secs = u.id.get_timestamp().map_or(0, |t| t.to_unix().0 as i64);
    date(&ist(secs, "%Y-%m-%d"))
}
pub async fn set_joined(db: &DatabaseConnection, id: Uuid, day: &str) -> R<()> {
    if day.is_empty() { return Ok(()); }
    date(day)?;
    let m = joining::ActiveModel { id: Set(id), day: Set(day.into()) };
    if joining::Entity::find_by_id(id).one(db).await?.is_some() { m.update(db).await?; } else { m.insert(db).await?; }
    Ok(())
}
/// One row per calendar day: (date, status, in, out). Approved corrections override raw punches.
async fn rows(app: &App, u: &user::Model, month: &str) -> R<Vec<Row>> {
    let category = category(&app.db, u.id).await?;
    let s = shift::Entity::find().filter(shift::Column::Category.eq(&category)).one(&app.db).await?;
    let (start_at, end_at, grace, full) = s.map_or(("09:30".into(), "17:30".into(), 15, 6), |s| (s.t_start, s.t_end, s.grace, s.full_hours));
    let first = date(&format!("{month}-01"))?;
    let (db, start, now, free) = (&app.db, joined(&app.db, u).await?, today(), holidays(&app.db).await?);
    let punches = attendance::Entity::find().filter(attendance::Column::UserId.eq(u.id)).filter(attendance::Column::Day.starts_with(month)).all(db).await?;
    let mut times: HashMap<String, (String, String)> = punches.into_iter().map(|a| (a.day, (ist(a.check_in, "%H:%M"), ist(a.check_out, "%H:%M")))).collect();
    for f in adjustment::Entity::find().filter(adjustment::Column::UserId.eq(u.id)).filter(adjustment::Column::Status.eq("approved")).order_by_asc(adjustment::Column::Id).all(db).await? {
        times.insert(f.day, (f.t_in, f.t_out));
    }
    let leaves = leave::Entity::find().filter(leave::Column::UserId.eq(u.id)).filter(leave::Column::Status.is_in(IN_FORCE)).all(db).await?;
    Ok(first.iter_days().take_while(|d| d.month() == first.month()).filter(|d| *d >= start).map(|d| d.to_string()).filter(|d| *d <= now).map(|day| {
        let t = times.get(&day);
        let kind = leaves.iter().find(|l| l.from_day <= day && l.to_day >= day).map(|l| l.kind.as_str());
        let off = date(&day).is_ok_and(|d| app.off.contains(&d.weekday().to_string()));
        let status = day_status(t.map(|t| t.1.as_str()), free.contains_key(&day), off, kind);
        let (a, b) = t.cloned().unwrap_or_default();
        let mut status = match status { "Absent" if day == now => "Not marked yet", "Missing check-out" if day == now => "Checked in", s => s };
        let mut flags = String::new();
        if status == "Present" && !off && !free.contains_key(&day) {
            let (half, late, early) = assess(&a, &b, &start_at, &end_at, grace, full);
            if half { status = "Half day"; }
            if late { flags += " late"; }
            if early { flags += " early"; }
        }
        (day.clone(), status, a, b, flags)
    }).collect())
}
fn count(r: &[Row]) -> Vec<String> {
    let n = |c: &str| r.iter().filter(|x| x.1 == c).count();
    let f = |c: &str| r.iter().filter(|x| x.4.contains(c)).count().to_string();
    let payable = ["Present", "On duty", "Leave", "Holiday", "Weekly off"].iter().map(|c| n(c)).sum::<usize>() as f64 + 0.5 * n("Half day") as f64;
    let mut v: Vec<String> = CATS.iter().map(|c| n(c).to_string()).collect();
    v.extend([f("late"), f("early"), format!("{payable:.1}")]);
    v
}
pub async fn category(db: &DatabaseConnection, id: Uuid) -> R<String> { Ok(profile::Entity::find_by_id(id).one(db).await?.map_or("permanent".into(), |p| p.category)) }
pub async fn set_profile(db: &DatabaseConnection, id: Uuid, category: &str, designation: &str) -> R<()> {
    if category.is_empty() && designation.is_empty() { return Ok(()); }
    let old = profile::Entity::find_by_id(id).one(db).await?;
    let pick = |new: &str, prev: Option<&String>, or: &str| if new.is_empty() { prev.cloned().unwrap_or_else(|| or.into()) } else { new.to_string() };
    let c = pick(category, old.as_ref().map(|p| &p.category), "permanent");
    if !CATEGORIES.contains(&c.as_str()) { return Err(bad("Unknown employee category.")); }
    let m = profile::ActiveModel { id: Set(id), category: Set(c), designation: Set(pick(designation, old.as_ref().map(|p| &p.designation), "")) };
    if old.is_some() { m.update(db).await?; } else { m.insert(db).await?; }
    Ok(())
}
pub async fn verify_location(app: &App, who: Uuid, lat: f64, lon: f64, accuracy: f64) -> R<()> {
    let mut result = app.campus.verify(lat, lon, accuracy);
    for c in campus::Entity::find().all(&app.db).await? {
        if result.is_err() && (Campus { lat: c.lat, lon: c.lon, radius_m: c.radius_m }).verify(lat, lon, accuracy).is_ok() { result = Ok(()); }
    }
    if let Err(e) = result { log(&app.db, who, format!("refused punch: {e}")).await?; return Err(bad(e)); }
    Ok(())
}
async fn team(app: &App, u: &user::Model) -> R<Vec<(user::Model, String)>> {
    let d = departments(&app.db).await?;
    Ok(user::Entity::find().order_by_asc(user::Column::Name).all(&app.db).await?.into_iter()
        .filter(|x| x.id == u.id || may_decide(u, x.id, &d))
        .map(|x| { let dept = d.get(&x.id).cloned().unwrap_or_default(); (x, dept) }).collect())
}
async fn csv(app: &App, u: &user::Model, month: &str) -> R<String> {
    let cell = |s: &str| format!("\"{}{}\"", if s.starts_with(['=', '+', '-', '@']) { "'" } else { "" }, s.replace('"', "\"\""));
    let mut out = format!("name,email,department,category,{},{}\n", CATS.join(","), HEAD.join(","));
    for (x, dept) in team(app, u).await? {
        let mut n = count(&rows(app, &x, month).await?);
        n.push(lectures(&app.db, x.id, month).await?);
        let n = n.join(",");
        let c = category(&app.db, x.id).await?;
        out += &format!("{},{},{},{c},{n}\n", cell(&x.name), cell(&x.email), cell(&dept));
    }
    Ok(out)
}
pub async fn month(State(app): S, Me(u, _): Me, Path(m): Path<String>, Query(q): Query<HashMap<String, String>>) -> R<Json<Value>> {
    let email = q.get("email").map_or(String::new(), |e| e.trim().to_lowercase());
    let who = if email.is_empty() { u } else { team(&app, &u).await?.into_iter().map(|x| x.0).find(|x| x.email == email).ok_or_else(deny)? };
    let r = rows(&app, &who, &m).await?;
    let stats: Vec<[String; 2]> = CATS.iter().chain(HEAD.iter()).zip(count(&r).into_iter().chain([lectures(&app.db, who.id, &m).await?])).map(|(c, n)| [c.to_string(), n]).collect();
    let rows: Vec<_> = r.iter().map(|x| [x.0.clone(), x.1.to_string(), x.2.clone(), x.3.clone(), x.4.trim().to_string()]).collect();
    Ok(Json(json!({"title": who.name, "stats": stats, "head": ["Date", "Status", "In", "Out", "Notes"], "rows": rows})))
}
pub async fn summary(State(app): S, Me(u, _): Me, Path(m): Path<String>) -> R<Json<Value>> {
    if u.role == "employee" { return Err(deny()); }
    let mut out = vec![];
    for (x, _) in team(&app, &u).await? {
        let mut row = vec![x.name.clone(), x.email.clone()];
        row.extend(count(&rows(&app, &x, &m).await?));
        row.push(lectures(&app.db, x.id, &m).await?);
        out.push(row);
    }
    let head: Vec<&str> = ["Name", "Email"].iter().chain(CATS.iter()).chain(HEAD.iter()).copied().collect();
    Ok(Json(json!({"head": head, "rows": out})))
}
pub async fn report(State(app): S, Me(u, _): Me, Path(m): Path<String>) -> R<impl IntoResponse> {
    admin(&u)?;
    let body = match closing::Entity::find().filter(closing::Column::Month.eq(&m)).one(&app.db).await? { Some(c) => c.summary, None => csv(&app, &u, &m).await? };
    Ok(([(header::CONTENT_TYPE, "text/csv; charset=utf-8"), (header::CONTENT_DISPOSITION, "attachment; filename=attendance.csv")], body))
}

#[derive(Deserialize, Default)] #[serde(default)] pub struct Fix { day: String, #[serde(rename = "in")] t_in: String, out: String, reason: String, #[serde(default)] email: String }
pub async fn correct(State(app): S, Me(u, _): Me, Json(f): Json<Fix>) -> R<Json<Value>> {
    let manual = !f.email.trim().is_empty();
    let who = if manual {
        admin(&u)?;
        user::Entity::find().filter(user::Column::Email.eq(f.email.trim().to_lowercase())).one(&app.db).await?.filter(|x| x.id != u.id).ok_or_else(|| bad("Enter another employee's email."))?
    } else { u.clone() };
    let t = |s: &str| NaiveTime::parse_from_str(s, "%H:%M").map_err(|_| bad("Enter in and out times."));
    if t(&f.out)? <= t(&f.t_in)? { return Err(bad("Out time must be after in time.")); }
    if date(&f.day)? < joined(&app.db, &who).await? || f.day > today() { return Err(bad("Date is outside the service period.")); }
    if f.reason.trim().is_empty() || f.reason.len() > 500 { return Err(bad("Give a reason (up to 500 characters).")); }
    let _g = app.writes.lock().await;
    open(&app.db, &f.day, &f.day).await?;
    log(&app.db, u.id, format!("{} for {} on {}: {}-{}", if manual { "manual attendance" } else { "correction requested" }, who.email, f.day, f.t_in, f.out)).await?;
    adjustment::ActiveModel { id: Set(Uuid::now_v7()), user_id: Set(who.id), day: Set(f.day), t_in: Set(f.t_in), t_out: Set(f.out), reason: Set(f.reason),
        status: Set(if manual { "approved" } else { "pending" }.into()), decided_by: Set(if manual { u.id } else { Uuid::nil() }) }.insert(&app.db).await?;
    ok()
}
#[derive(Deserialize)] pub struct Decide { approve: bool }
pub async fn decide_fix(State(app): S, Me(u, _): Me, Path(id): Path<String>, Json(d): Json<Decide>) -> R<Json<Value>> {
    let _g = app.writes.lock().await;
    let f = adjustment::Entity::find_by_id(uid(&id)?).one(&app.db).await?.ok_or_else(|| bad("Unknown request"))?;
    if f.status != "pending" || !may_decide(&u, f.user_id, &departments(&app.db).await?) { return Err(deny()); }
    open(&app.db, &f.day, &f.day).await?;
    log(&app.db, u.id, format!("correction {id} {}", if d.approve { "approved" } else { "rejected" })).await?;
    let mut f = f.into_active_model();
    f.status = Set(if d.approve { "approved" } else { "rejected" }.into());
    f.decided_by = Set(u.id);
    f.update(&app.db).await?;
    ok()
}
pub async fn cancel(State(app): S, Me(u, _): Me, Path(id): Path<String>) -> R<Json<Value>> {
    let _g = app.writes.lock().await;
    let l = leave::Entity::find_by_id(uid(&id)?).one(&app.db).await?.filter(|l| l.user_id == u.id).ok_or_else(deny)?;
    if !(l.status == "pending" || l.status == "hold") || crate::workflow::approved_once(&app.db, l.id).await? { return Err(bad("Only a request awaiting approval can be cancelled. Ask for revocation instead.")); }
    open(&app.db, &l.from_day, &l.to_day).await?;
    log(&app.db, u.id, format!("cancelled leave {} to {}", l.from_day, l.to_day)).await?;
    let mut l = l.into_active_model();
    l.status = Set("cancelled".into());
    l.update(&app.db).await?;
    ok()
}
type Body = Json<HashMap<String, String>>;
/// Admin actions: holiday, close or reopen a month, leave rule, balance adjustment.
pub async fn manage(State(app): S, Me(u, _): Me, Path(what): Path<String>, Json(b): Body) -> R<Json<Value>> {
    admin(&u)?;
    let get = |k: &str| b.get(k).map_or(String::new(), |v| v.trim().to_string());
    let num = |k: &str| get(k).parse::<i64>().ok().filter(|n| n.abs() <= 366).ok_or_else(|| bad("Enter a number up to 366."));
    let _g = app.writes.lock().await;
    let db = &app.db;
    match what.as_str() {
        "holiday" => {
            let day = date(&get("day"))?.to_string();
            open(db, &day, &day).await?;
            holiday::Entity::delete_many().filter(holiday::Column::Day.eq(&day)).exec(db).await?;
            if !get("name").is_empty() { holiday::ActiveModel { id: Set(Uuid::now_v7()), day: Set(day), name: Set(get("name")) }.insert(db).await?; }
        }
        "close" => {
            let m = get("month");
            date(&format!("{m}-01"))?;
            if let Some(c) = closing::Entity::find().filter(closing::Column::Month.eq(&m)).one(db).await? {
                if get("reason").is_empty() { return Err(bad("Month is closed. Give a reason to reopen it.")); }
                closing::Entity::delete_by_id(c.id).exec(db).await?;
            } else {
                if m.as_str() >= &today()[..7] { return Err(bad("Only a finished month can be closed.")); }
                let fixes = adjustment::Entity::find().filter(adjustment::Column::Status.eq("pending")).filter(adjustment::Column::Day.starts_with(&m)).one(db).await?;
                let waiting = leave::Entity::find().filter(leave::Column::Status.is_in(["pending", "hold", "revoke requested"])).all(db).await?.iter().any(|l| l.from_day[..7] <= *m && l.to_day[..7] >= *m);
                if fixes.is_some() || waiting { return Err(bad("Decide all pending requests for this month first.")); }
                closing::ActiveModel { id: Set(Uuid::now_v7()), summary: Set(csv(&app, &u, &m).await?), month: Set(m) }.insert(db).await?;
            }
        }
        "rule" => {
            let (kind, quota, count_off) = (get("kind").to_lowercase(), num("quota")?, get("count_off") == "yes");
            if kind.is_empty() || quota < 0 { return Err(bad("Enter a leave type and yearly quota.")); }
            match rule::Entity::find().filter(rule::Column::Kind.eq(&kind)).one(db).await? {
                Some(r) => { let mut r = r.into_active_model(); r.quota = Set(quota); r.count_off = Set(count_off); r.update(db).await?; }
                None => { rule::ActiveModel { id: Set(Uuid::now_v7()), kind: Set(kind), quota: Set(quota), count_off: Set(count_off) }.insert(db).await?; }
            }
        }
        "balance" => {
            let who = user::Entity::find().filter(user::Column::Email.eq(get("email").to_lowercase())).one(db).await?.ok_or_else(|| bad("No employee with that email."))?;
            if who.id == u.id || get("note").is_empty() { return Err(bad("Give a note; you cannot adjust your own balance.")); }
            let id = Uuid::now_v7();
            ledger::ActiveModel { id: Set(id), key: Set(id.to_string()), user_id: Set(who.id), kind: Set(get("kind").to_lowercase()), year: Set(today()[..4].into()), days: Set(num("days")?), note: Set(get("note")) }.insert(db).await?;
        }
        "shift" => {
            let (c, a, z) = (get("category"), get("start"), get("end"));
            if !CATEGORIES.contains(&c.as_str()) || time(&a).is_none() || time(&a) >= time(&z) { return Err(bad("Choose a category and valid times.")); }
            shift::Entity::delete_many().filter(shift::Column::Category.eq(&c)).exec(db).await?;
            shift::ActiveModel { id: Set(Uuid::now_v7()), category: Set(c), t_start: Set(a), t_end: Set(z), grace: Set(num("grace")?), full_hours: Set(num("full_hours")?) }.insert(db).await?;
        }
        "quota" => {
            let (c, kind) = (get("category"), get("kind").to_lowercase());
            if !CATEGORIES.contains(&c.as_str()) || kind.is_empty() || num("days")? < 0 { return Err(bad("Choose a category, leave type and days.")); }
            let key = format!("{c}:{kind}");
            quota::Entity::delete_many().filter(quota::Column::Key.eq(&key)).exec(db).await?;
            quota::ActiveModel { id: Set(Uuid::now_v7()), key: Set(key), days: Set(num("days")?) }.insert(db).await?;
        }
        "campus" => {
            if u.role != "admin" { return Err(deny()); }
            let name = get("name");
            if name.is_empty() { return Err(bad("Enter the campus name.")); }
            let f = |k: &str| get(k).parse::<f64>().ok().filter(|x| x.is_finite());
            campus::Entity::delete_many().filter(campus::Column::Name.eq(&name)).exec(db).await?;
            if !get("lat").is_empty() {
                let (Some(lat), Some(lon), Some(radius)) = (f("lat"), f("lon"), f("radius")) else { return Err(bad("Enter valid coordinates and radius.")) };
                campus::ActiveModel { id: Set(Uuid::now_v7()), name: Set(name), lat: Set(lat), lon: Set(lon), radius_m: Set(radius) }.insert(db).await?;
            }
        }
        "import" => {
            // Passwords are never written to the audit log.
            let (mut done, mut failed) = (0, vec![]);
            for (i, line) in get("csv").lines().enumerate().filter(|l| !l.1.trim().is_empty()) {
                let v: Vec<&str> = line.split(',').map(str::trim).collect();
                if v.len() != 7 || (v[3] == "admin" && u.role != "admin") || !CATEGORIES.contains(&v[5]) || (!v[6].is_empty() && from_dmy(v[6]).is_none()) { failed.push(i + 1); continue; }
                match create_user(db, v[0], v[1], v[2], v[3]).await {
                    Ok(id) => { set_department(db, id, v[4]).await?; set_profile(db, id, v[5], "").await?; set_joined(db, id, &from_dmy(v[6]).unwrap_or_default()).await?; done += 1; }
                    Err(_) => failed.push(i + 1),
                }
            }
            log(db, u.id, format!("imported {done} employees")).await?;
            return if failed.is_empty() { ok() } else { Err(bad(&format!("Imported {done}. Check lines {failed:?}."))) };
        }
        _ => return Err(deny()),
    }
    log(db, u.id, format!("{what}: {}", json!(b))).await?;
    ok()
}
/// Credits the yearly quota once, then: balance = ledger entries - pending and approved leave.
pub async fn balance(db: &DatabaseConnection, user: Uuid, r: &rule::Model, year: &str) -> R<i64> {
    let key = format!("{user}:{}:{year}", r.kind);
    if ledger::Entity::find().filter(ledger::Column::Key.eq(&key)).one(db).await?.is_none() {
        ledger::ActiveModel { id: Set(Uuid::now_v7()), key: Set(key), user_id: Set(user), kind: Set(r.kind.clone()), year: Set(year.into()), days: Set(match quota::Entity::find().filter(quota::Column::Key.eq(format!("{}:{}", category(db, user).await?, r.kind))).one(db).await? { Some(q) => q.days, None => r.quota }), note: Set("yearly credit".into()) }.insert(db).await?;
    }
    let credit: i64 = ledger::Entity::find().filter(ledger::Column::UserId.eq(user)).filter(ledger::Column::Kind.eq(&r.kind)).filter(ledger::Column::Year.eq(year)).all(db).await?.iter().map(|e| e.days).sum();
    let used: i64 = leave::Entity::find().filter(leave::Column::UserId.eq(user)).filter(leave::Column::Kind.eq(&r.kind)).filter(leave::Column::Status.is_in(ACTIVE)).filter(leave::Column::FromDay.starts_with(year)).all(db).await?.iter().map(|l| l.days).sum();
    Ok(credit - used)
}
pub async fn panel(app: &App, u: &user::Model) -> R<Value> {
    let (db, now) = (&app.db, today());
    let guard = app.writes.lock().await;
    let mut balances = vec![];
    let rules = rule::Entity::find().all(db).await?;
    for r in &rules { let left = balance(db, u.id, r, &now[..4]).await?; if r.kind != "on-duty" && r.kind != "unpaid" { balances.push(json!({"kind": r.kind, "left": left})); } }
    drop(guard);
    let mut start = date(&now)?;
    for (x, _) in team(app, u).await? { start = start.min(joined(db, &x).await?); }
    let depts = departments(db).await?;
    let names: HashMap<Uuid, String> = user::Entity::find().all(db).await?.into_iter().map(|x| (x.id, x.name)).collect();
    let name = |id: Uuid| names.get(&id).cloned().unwrap_or_default();
    let mut tasks = vec![];
    for f in adjustment::Entity::find().filter(adjustment::Column::Status.eq("pending")).all(db).await? {
        if may_decide(u, f.user_id, &depts) {
            tasks.push(json!({"text": format!("Correction: {}, {} {}-{}: {}", name(f.user_id), f.day, f.t_in, f.t_out, f.reason), "url": format!("/api/correction/{}", f.id), "buttons": [["Approve", {"approve": true}], ["Reject", {"approve": false}]]}));
        }
    }
    for l in leave::Entity::find().filter(leave::Column::UserId.eq(u.id)).all(db).await? {
        let waiting = l.status == "pending" || l.status == "hold";
        let revoke = l.status == "approved" && l.from_day > now || waiting && crate::workflow::approved_once(db, l.id).await?;
        if revoke || waiting {
            let (path, label) = if revoke { ("revoke", "Revoke leave") } else { ("cancel", "Cancel request") };
            tasks.push(json!({"own": true, "comment": revoke, "text": format!("My {} leave, {} to {} ({})", l.kind, l.from_day, l.to_day, l.status), "url": format!("/api/leaves/{}/{path}", l.id), "buttons": [[label, {}]]}));
        }
    }
    let (leave_tasks, my_leaves) = crate::workflow::leave_views(app, u, &depts).await?;
    tasks.extend(leave_tasks);
    let mut my_lectures = vec![];
    for l in lecture::Entity::find().order_by_desc(lecture::Column::Day).all(db).await? {
        if l.status == "pending" && may_decide(u, l.user_id, &depts) {
            tasks.push(json!({"text": format!("Lectures: {}, {} x{} {}", name(l.user_id), l.day, l.count, l.subject), "url": format!("/api/lectures/{}", l.id), "buttons": [["Approve", {"approve": true}], ["Unapprove", {"approve": false}]]}));
        }
        if l.user_id == u.id { my_lectures.push([l.day, l.subject, l.count.to_string(), l.status]); }
    }
    let ledger: Vec<String> = ledger::Entity::find().filter(ledger::Column::UserId.eq(u.id)).order_by_desc(ledger::Column::Id).all(db).await?.iter().filter(|e| e.kind != "on-duty").map(|e| format!("{} {}: {:+} ({})", e.year, e.kind, e.days, e.note)).collect();
    let audit: Vec<String> = if u.role == "admin" { audit::Entity::find().order_by_desc(audit::Column::Id).limit(50).all(db).await?.iter().map(|a| format!("{} {}: {}", ist(a.at, "%Y-%m-%d %H:%M"), name(a.actor), a.action)).collect() } else { vec![] };
    let mut off: Vec<String> = holidays(db).await?.into_iter().filter(|h| h.0[..4] == now[..4]).map(|h| format!("{} {}", h.0, h.1)).collect();
    off.sort();
    let closed: Vec<String> = closing::Entity::find().all(db).await?.into_iter().map(|c| c.month).collect();
    let mut today_line = String::new();
    if u.role != "employee" {
        let ids: Vec<Uuid> = team(app, u).await?.into_iter().map(|x| x.0.id).collect();
        let present = attendance::Entity::find().filter(attendance::Column::Day.eq(&now)).all(db).await?.iter().filter(|a| ids.contains(&a.user_id)).count();
        let away = leave::Entity::find().filter(leave::Column::Status.is_in(IN_FORCE)).all(db).await?.iter().filter(|l| ids.contains(&l.user_id) && l.from_day <= now && l.to_day >= now).count();
        today_line = format!("Today: {present} of {} checked in, {away} on leave or duty", ids.len());
    }
    Ok(json!({"my_leaves": my_leaves, "lectures": my_lectures, "today": today_line, "months": months(start, date(&now)?), "kinds": rules.iter().map(|r| r.kind.clone()).collect::<Vec<_>>(), "balances": balances, "tasks": tasks, "ledger": ledger, "audit": audit, "holidays": off, "closed": closed}))
}
