//! Daily attendance and the monthly register for classes 1 to 12.
use axum::{extract::{Query, State}, http::{header, HeaderMap, StatusCode}, response::{Html, IntoResponse}, Json};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, DbErr, Statement, TransactionTrait, Value};
use shared::*;
use std::collections::HashMap;
use crate::{academic::{esc, heading, records, PAGE}, auth::{internal, Error}, master::{role, rows_of}, App};

const ALL: &[Role] = &[Role::Admin, Role::Clerk, Role::Teacher];

pub async fn migrate(db: &DatabaseConnection) -> Result<(), DbErr> {
    db.execute_unprepared("CREATE TABLE IF NOT EXISTS attendance (student TEXT NOT NULL, class INTEGER NOT NULL, date TEXT NOT NULL, present INTEGER NOT NULL, PRIMARY KEY (student, date))").await?;
    Ok(())
}

fn sql(q: &str, v: Vec<Value>) -> Statement { Statement::from_sql_and_values(DbBackend::Sqlite, q, v) }
fn bad(m: impl Into<String>) -> Error { (StatusCode::BAD_REQUEST, m.into()) }

/// (year, month) from YYYY-MM...
fn year_month(d: &str) -> Result<(i32, u32), Error> {
    let y = d.get(..4).and_then(|x| x.parse().ok());
    let m = d.get(5..7).and_then(|x| x.parse().ok()).filter(|m| (1..=12).contains(m));
    y.zip(m).ok_or_else(|| bad("Choose a valid date"))
}
fn academic_year(d: &str) -> Result<i32, Error> { let (y, m) = year_month(d)?; Ok(if m <= 5 { y - 1 } else { y }) }
fn days_in(y: i32, m: u32) -> u32 {
    match m { 2 => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 }, 4 | 6 | 9 | 11 => 30, _ => 31 }
}
/// 0 = Sunday.
fn weekday(y: i32, m: u32, d: u32) -> u32 {
    let y = if m < 3 { y - 1 } else { y };
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    ((y + y / 4 - y / 100 + y / 400 + t[m as usize - 1] + d as i32) % 7) as u32
}

/// Current students of one class in roll number order.
async fn class_of<C: ConnectionTrait>(db: &C, q: &Row, date: &str) -> Result<Vec<Row>, Error> {
    if q.get("class").is_none_or(|c| c.is_empty()) { return Err(bad("Choose a class")); }
    let mut f: Row = ["class", "division", "admission_faculty"].iter().filter_map(|k| q.get(*k).map(|v| (k.to_string(), v.clone()))).collect();
    f.insert("year".into(), academic_year(date)?.to_string());
    f.insert("left".into(), "0".into());
    records(db, &f).await
}

pub async fn day(State(app): State<App>, h: HeaderMap, Query(q): Query<Row>) -> Result<Json<Vec<Row>>, Error> {
    role(&app, &h, ALL).await?;
    let date = q.get("date").cloned().unwrap_or_default();
    let mut rows = class_of(&app.db, &q, &date).await?;
    let found = app.db.query_all_raw(sql("SELECT student, present FROM attendance WHERE date = ?", vec![date.into()])).await.map_err(internal)?;
    let marks: HashMap<String, i64> = found.iter().filter_map(|r| Some((r.try_get("", "student").ok()?, r.try_get("", "present").ok()?))).collect();
    for r in &mut rows {
        let m = marks.get(&r["id"]).map(|m| m.to_string()).unwrap_or_default();
        r.insert("present".into(), m);
    }
    Ok(Json(rows))
}

pub async fn save(State(app): State<App>, h: HeaderMap, Json(a): Json<Attendance>) -> Result<String, Error> {
    role(&app, &h, ALL).await?;
    check_field(&Field { name: "date", label: "Date", max: 10, min: 0, required: true, input: "date" }, &a.date).map_err(bad)?;
    let (y, m) = year_month(&a.date)?;
    let d: u32 = a.date[8..].parse().map_err(|_| bad("Invalid date"))?;
    if d == 0 || d > days_in(y, m) { return Err(bad("Invalid date")); }
    if weekday(y, m, d) == 0 { return Err(bad("That date is a Sunday")); }
    let today = app.db.query_one_raw(sql("SELECT date('now','localtime') AS d", vec![])).await.map_err(internal)?.ok_or_else(|| bad("No date"))?;
    if a.date > today.try_get::<String>("", "d").map_err(internal)? { return Err(bad("Attendance cannot be marked for a future date")); }
    if let Some(h) = rows_of(&app.db, "holiday").await?.iter().find(|h| h["date"] == a.date) { return Err(bad(format!("That date is a holiday: {}", h["name"]))); }
    if a.marks.is_empty() { return Err(bad("No students to save")); }
    let class: i64 = a.class.parse().map_err(|_| bad("Choose a class"))?;
    let tx = app.db.begin().await.map_err(internal)?;
    let students = records(&tx, &Row::from([("class".into(), a.class.clone()), ("year".into(), academic_year(&a.date)?.to_string()), ("left".into(), "0".into())])).await?;
    for mark in &a.marks {
        if !students.iter().any(|s| s["id"] == mark.id) { return Err(bad("A student is not in this class")); }
        tx.execute_raw(sql("INSERT OR REPLACE INTO attendance (student, class, date, present) VALUES (?, ?, ?, ?)",
            vec![mark.id.clone().into(), class.into(), a.date.clone().into(), (mark.present as i64).into()])).await.map_err(internal)?;
    }
    tx.commit().await.map_err(internal)?;
    let present = a.marks.iter().filter(|m| m.present).count();
    Ok(format!("Saved: {present} present, {} absent", a.marks.len() - present))
}

/// Header row, then one row per student, then boys and girls present for each day.
async fn grid<C: ConnectionTrait>(db: &C, q: &Row) -> Result<Vec<Vec<String>>, Error> {
    let month = q.get("month").cloned().unwrap_or_default();
    let (y, m) = year_month(&month)?;
    let month = format!("{y:04}-{m:02}");
    let students = class_of(db, q, &month).await?;
    let holidays: Vec<String> = rows_of(db, "holiday").await?.iter().map(|h| h["date"].clone()).collect();
    let found = db.query_all_raw(sql("SELECT student, date, present FROM attendance WHERE substr(date, 1, 7) = ?", vec![month.clone().into()])).await.map_err(internal)?;
    let marks: HashMap<(String, String), i64> = found.iter().filter_map(|r| Some(((r.try_get("", "student").ok()?, r.try_get("", "date").ok()?), r.try_get("", "present").ok()?))).collect();
    let days = days_in(y, m);
    let mut out = vec![["Roll", "Name", "Gender"].iter().map(|s| s.to_string()).chain((1..=days).map(|d| d.to_string())).chain(["Present".into(), "Absent".into()]).collect::<Vec<_>>()];
    let mut boys = vec![0; days as usize];
    let mut girls = vec![0; days as usize];
    for s in &students {
        let mut line = vec![s["rollno"].clone(), s["name"].clone(), s["sex"].clone()];
        let (mut present, mut absent) = (0, 0);
        for d in 1..=days {
            let date = format!("{month}-{d:02}");
            line.push(match marks.get(&(s["id"].clone(), date.clone())) {
                Some(1) => {
                    present += 1;
                    if s["sex"] == "MALE" { boys[d as usize - 1] += 1 } else if s["sex"] == "FEMALE" { girls[d as usize - 1] += 1 }
                    "P".into()
                }
                Some(_) => { absent += 1; "A".into() }
                None if holidays.contains(&date) => "H".into(),
                None if weekday(y, m, d) == 0 => "S".into(),
                None => String::new(),
            });
        }
        line.extend([present.to_string(), absent.to_string()]);
        out.push(line);
    }
    for (label, counts) in [("Boys present", boys), ("Girls present", girls)] {
        let mut line = vec![String::new(), label.to_string(), String::new()];
        line.extend(counts.iter().map(|c: &i32| c.to_string()));
        line.extend([counts.iter().sum::<i32>().to_string(), String::new()]);
        out.push(line);
    }
    Ok(out)
}

pub async fn register(State(app): State<App>, h: HeaderMap, Query(q): Query<Row>) -> Result<Html<String>, Error> {
    role(&app, &h, ALL).await?;
    let rows: String = grid(&app.db, &q).await?.iter().enumerate().map(|(i, line)| {
        let tag = if i == 0 { "th" } else { "td" };
        format!("<tr>{}</tr>", line.iter().enumerate().filter(|(c, _)| *c != 2).map(|(_, v)| format!("<{tag}>{}</{tag}>", esc(v))).collect::<String>())
    }).collect();
    let title = format!("Month: {} &middot; Class: {} {}", esc(&q["month"]), esc(&q["class"]), esc(q.get("division").map(String::as_str).unwrap_or("")));
    Ok(Html(format!("{PAGE}<title>Attendance Register</title><style>@page{{size:A4 landscape;margin:8mm}}table{{width:100%;border-collapse:collapse;font:10px sans-serif}}td,th{{border:1px solid #000;padding:1px 2px;text-align:center}}td:nth-child(2){{text-align:left;white-space:nowrap}}</style>{}<h3 class=c>ATTENDANCE REGISTER</h3><p>{title}</p><table>{rows}</table><p>P = present, A = absent, H = holiday, S = Sunday</p>", heading(&app.db).await?)))
}

pub async fn export(State(app): State<App>, h: HeaderMap, Query(q): Query<Row>) -> Result<impl IntoResponse, Error> {
    role(&app, &h, ALL).await?;
    let mut book = rust_xlsxwriter::Workbook::new();
    let sheet = book.add_worksheet();
    for (r, line) in grid(&app.db, &q).await?.iter().enumerate() {
        for (c, v) in line.iter().enumerate() { sheet.write_string(r as u32, c as u16, v).map_err(internal)?; }
    }
    let data = book.save_to_buffer().map_err(internal)?;
    Ok(([(header::CONTENT_TYPE, "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"), (header::CONTENT_DISPOSITION, "attachment; filename=\"attendance.xlsx\"")], data))
}
