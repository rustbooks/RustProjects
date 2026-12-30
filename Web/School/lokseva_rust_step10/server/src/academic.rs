//! Class history, certificates and reports for classes 1 to 12.
use axum::{extract::{Path, Query, State}, http::{header, HeaderMap, StatusCode}, response::{Html, IntoResponse}, Json};
use base64::Engine;
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, DbErr, Statement, TransactionTrait, Value};
use shared::*;
use std::collections::HashMap;
use crate::{auth::{internal, Error}, master::{role, rows_of}, App};

const WRITERS: &[Role] = &[Role::Admin, Role::Clerk];
const EVERYONE: &[Role] = &[Role::Admin, Role::Clerk, Role::Teacher];

pub async fn migrate(db: &DatabaseConnection) -> Result<(), DbErr> {
    db.execute_unprepared(
        "CREATE TABLE IF NOT EXISTS enrolment (student TEXT NOT NULL, class INTEGER NOT NULL, year INTEGER NOT NULL, division TEXT NOT NULL DEFAULT '', rollno TEXT NOT NULL DEFAULT '', PRIMARY KEY (student, class));
         CREATE TABLE IF NOT EXISTS lc (student TEXT PRIMARY KEY, sr INTEGER NOT NULL, data TEXT NOT NULL, leaving_year INTEGER NOT NULL, printed INTEGER NOT NULL DEFAULT 0, duplicates INTEGER NOT NULL DEFAULT 0, dup_sr INTEGER NOT NULL DEFAULT 0, dup_date TEXT NOT NULL DEFAULT '');
         CREATE TABLE IF NOT EXISTS bonafide (id INTEGER PRIMARY KEY AUTOINCREMENT, student TEXT NOT NULL, data TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS award (id INTEGER PRIMARY KEY AUTOINCREMENT, student TEXT NOT NULL, scheme TEXT NOT NULL, year INTEGER NOT NULL, class INTEGER NOT NULL, division TEXT NOT NULL, amount INTEGER NOT NULL, months INTEGER NOT NULL, UNIQUE (student, scheme, year));
         CREATE TABLE IF NOT EXISTS lc_serial (id INTEGER PRIMARY KEY AUTOINCREMENT);
         INSERT OR IGNORE INTO enrolment (student, class, year, division, rollno)
           SELECT id, CAST(adm_class AS INTEGER), CAST(admyear AS INTEGER), division, rollno FROM m_primary;",
    ).await?;
    Ok(())
}

fn sql(q: &str, v: Vec<Value>) -> Statement { Statement::from_sql_and_values(DbBackend::Sqlite, q, v) }
fn bad(m: impl Into<String>) -> Error { (StatusCode::BAD_REQUEST, m.into()) }
async fn exec<C: ConnectionTrait>(db: &C, q: &str, v: Vec<Value>) -> Result<(), Error> { db.execute_raw(sql(q, v)).await.map_err(internal)?; Ok(()) }

/// One row per student per class studied, with names instead of ids.
pub(crate) async fn records<C: ConnectionTrait>(db: &C, filter: &Row) -> Result<Vec<Row>, Error> {
    let students: HashMap<String, Row> = rows_of(db, "primary").await?.into_iter().map(|r| (r["id"].clone(), r)).collect();
    let mut names = HashMap::new();
    let mut category_of = HashMap::new();
    for k in ["division", "religion", "caste", "subcaste", "category"] {
        for r in rows_of(db, k).await? {
            if k == "caste" { category_of.insert(r["id"].clone(), r["category"].clone()); }
            names.insert(r["id"].clone(), r["name"].clone());
        }
    }
    let name = |id: &str| names.get(id).cloned().unwrap_or_default();
    let found = db.query_all_raw(sql("SELECT e.student, e.class, e.year, e.division, e.rollno, (e.class = (SELECT MAX(class) FROM enrolment x WHERE x.student = e.student)) AS cur, (l.student IS NOT NULL) AS gone FROM enrolment e LEFT JOIN lc l ON l.student = e.student", vec![])).await.map_err(internal)?;
    let mut out = Vec::new();
    for r in found {
        let id: String = r.try_get("", "student").map_err(internal)?;
        let Some(s) = students.get(&id) else { continue };
        let number = |c: &str| r.try_get::<i64>("", c).map_err(internal);
        let division: String = r.try_get("", "division").map_err(internal)?;
        let mut row = Row::new();
        for (k, v) in [("id", id.clone()), ("class", number("class")?.to_string()), ("year", number("year")?.to_string()),
            ("division", name(&division)), ("rollno", r.try_get("", "rollno").map_err(internal)?),
            ("current", number("cur")?.to_string()), ("left", number("gone")?.to_string()),
            ("name", format!("{} {} {}", s["lname"], s["fname"], s["faname"])),
            ("religion", name(&s["religion"])), ("caste", name(&s["cast"])), ("subcaste", name(&s["subcast"])),
            ("category", category_of.get(&s["cast"]).map(|c| name(c)).unwrap_or_default())] {
            row.insert(k.into(), v);
        }
        for k in ["prn", "sex", "bpl", "pwd", "minority", "admyear", "admission_faculty"] { row.insert(k.into(), s[k].clone()); }
        if filter.iter().all(|(k, v)| v.is_empty() || row.get(k).is_some_and(|x| x.eq_ignore_ascii_case(v))) { out.push(row); }
    }
    // Class order, then roll number; students without one follow by name.
    out.sort_by_key(|r| (r["class"].parse::<u8>().unwrap_or(0), r["division"].clone(), r["rollno"].parse::<u32>().unwrap_or(u32::MAX), r["name"].clone()));
    Ok(out)
}

pub async fn students(State(app): State<App>, h: HeaderMap, Query(q): Query<Row>) -> Result<Json<Vec<Row>>, Error> {
    role(&app, &h, EVERYONE).await?;
    Ok(Json(records(&app.db, &q).await?))
}

pub async fn report(State(app): State<App>, h: HeaderMap, Query(q): Query<Row>) -> Result<impl IntoResponse, Error> {
    role(&app, &h, EVERYONE).await?;
    let columns = ["prn", "name", "class", "admission_faculty", "division", "rollno", "year", "admyear", "sex", "religion", "category", "caste", "subcaste", "bpl", "pwd", "minority"];
    let mut book = rust_xlsxwriter::Workbook::new();
    let sheet = book.add_worksheet();
    for (c, t) in columns.iter().enumerate() { sheet.write_string(0, c as u16, t.to_uppercase()).map_err(internal)?; }
    let found = records(&app.db, &q).await?;
    let (boys, girls, total) = counts(&found);
    sheet.write_string(found.len() as u32 + 2, 0, format!("Boys: {boys}   Girls: {girls}   Total: {total}")).map_err(internal)?;
    for (n, r) in found.iter().enumerate() {
        for (c, k) in columns.iter().enumerate() { sheet.write_string(n as u32 + 1, c as u16, &r[*k]).map_err(internal)?; }
    }
    let data = book.save_to_buffer().map_err(internal)?;
    Ok(([(header::CONTENT_TYPE, "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"), (header::CONTENT_DISPOSITION, "attachment; filename=\"report.xlsx\"")], data))
}

/// promote: next class and year. retain: repeat the class next year. demote: undo the last promotion.
pub async fn move_students(State(app): State<App>, h: HeaderMap, Json(m): Json<Move>) -> Result<String, Error> {
    role(&app, &h, WRITERS).await?;
    if !m.division.is_empty() && !rows_of(&app.db, "division").await?.iter().any(|d| d["id"] == m.division) { return Err(bad("Unknown division")); }
    let _g = app.setup_lock.lock().await;
    let tx = app.db.begin().await.map_err(internal)?;
    let all = records(&tx, &Row::from([("current".into(), "1".into())])).await?;
    for id in &m.ids {
        let s = all.iter().find(|r| &r["id"] == id).ok_or_else(|| bad("Student not found"))?;
        let name = &s["name"];
        if s["left"] == "1" { return Err(bad(format!("{name}: leaving certificate already generated"))); }
        let class: i64 = s["class"].parse().map_err(internal)?;
        let year: i64 = s["year"].parse().map_err(internal)?;
        match m.action.as_str() {
            "promote" => {
                if class >= 12 { return Err(bad(format!("{name} is in class 12. Generate a leaving certificate instead."))); }
                if class == 10 {
                    if !["SCIENCE", "COMMERCE", "ARTS", "VOCATIONAL"].contains(&m.stream.as_str()) { return Err(bad("Choose a stream to promote into class 11")); }
                    exec(&tx, "UPDATE m_primary SET admission_faculty = ? WHERE id = ?", vec![m.stream.clone().into(), id.clone().into()]).await?;
                }
                exec(&tx, "INSERT INTO enrolment (student, class, year, division) VALUES (?, ?, ?, COALESCE(NULLIF(?, ''), (SELECT division FROM enrolment WHERE student = ? AND class = ?)))",
                    vec![id.clone().into(), (class + 1).into(), (year + 1).into(), m.division.clone().into(), id.clone().into(), class.into()]).await?;
            }
            "retain" => exec(&tx, "UPDATE enrolment SET rollno = '', year = ?, division = COALESCE(NULLIF(?, ''), division) WHERE student = ? AND class = ?",
                    vec![(year + 1).into(), m.division.clone().into(), id.clone().into(), class.into()]).await?,
            "demote" => {
                if all_classes(&tx, id).await? < 2 { return Err(bad(format!("{name} is in the admission class and cannot be demoted"))); }
                exec(&tx, "DELETE FROM enrolment WHERE student = ? AND class = ?", vec![id.clone().into(), class.into()]).await?;
            }
            _ => return Err(bad("Unknown action")),
        }
    }
    tx.commit().await.map_err(internal)?;
    Ok(format!("{} student(s) updated", m.ids.len()))
}

async fn all_classes<C: ConnectionTrait>(db: &C, id: &str) -> Result<i64, Error> {
    let r = db.query_one_raw(sql("SELECT COUNT(*) AS n FROM enrolment WHERE student = ?", vec![id.into()])).await.map_err(internal)?;
    r.ok_or_else(|| bad("Not found"))?.try_get("", "n").map_err(internal)
}

async fn serial<C: ConnectionTrait>(db: &C) -> Result<i64, Error> {
    let r = db.execute_raw(sql("INSERT INTO lc_serial DEFAULT VALUES", vec![])).await.map_err(internal)?;
    Ok(r.last_insert_id() as i64)
}

fn words(date: &str) -> Option<String> {
    const D: [&str; 31] = ["FIRST","SECOND","THIRD","FOURTH","FIFTH","SIXTH","SEVENTH","EIGHTH","NINTH","TENTH","ELEVENTH","TWELFTH","THIRTEENTH","FOURTEENTH","FIFTEENTH","SIXTEENTH","SEVENTEENTH","EIGHTEENTH","NINETEENTH","TWENTIETH","TWENTY-FIRST","TWENTY-SECOND","TWENTY-THIRD","TWENTY-FOURTH","TWENTY-FIFTH","TWENTY-SIXTH","TWENTY-SEVENTH","TWENTY-EIGHTH","TWENTY-NINTH","THIRTIETH","THIRTY-FIRST"];
    const M: [&str; 12] = ["JANUARY","FEBRUARY","MARCH","APRIL","MAY","JUNE","JULY","AUGUST","SEPTEMBER","OCTOBER","NOVEMBER","DECEMBER"];
    const ONES: [&str; 20] = ["","ONE","TWO","THREE","FOUR","FIVE","SIX","SEVEN","EIGHT","NINE","TEN","ELEVEN","TWELVE","THIRTEEN","FOURTEEN","FIFTEEN","SIXTEEN","SEVENTEEN","EIGHTEEN","NINETEEN"];
    const TENS: [&str; 10] = ["","","TWENTY","THIRTY","FORTY","FIFTY","SIXTY","SEVENTY","EIGHTY","NINETY"];
    let mut p = date.split('-').map(|x| x.parse::<usize>().ok());
    let (y, m, d) = (p.next()??, p.next()??, p.next()??);
    let n = y % 100;
    let tail = if n < 20 { ONES[n].to_string() } else if n % 10 == 0 { TENS[n / 10].to_string() } else { format!("{}-{}", TENS[n / 10], ONES[n % 10]) };
    let century = match y / 100 { 19 => "NINETEEN", 20 => "TWO THOUSAND", _ => return None };
    Some(format!("{} {} {century} {tail}", D.get(d.checked_sub(1)?)?, M.get(m.checked_sub(1)?)?).trim().to_string())
}
fn dmy(d: &str) -> String { d.split('-').rev().collect::<Vec<_>>().join("-") }

pub async fn generate(State(app): State<App>, h: HeaderMap, Json(mut q): Json<LcRequest>) -> Result<String, Error> {
    for d in [&mut q.leaving, &mut q.issue] { if let Some(iso) = to_iso(d) { *d = iso; } }
    role(&app, &h, WRITERS).await?;
    let date = |name, v: &str, required| check_field(&Field { name: "date", label: name, max: 10, min: 0, required, input: "date" }, v).map_err(bad);
    date("Date of leaving", &q.leaving, true)?;
    date("Date of issue", &q.issue, false)?;
    for (label, v) in [("Progress", &q.progress), ("Conduct", &q.conduct), ("Reason", &q.reason), ("Studying in", &q.studying)] {
        if v.trim().is_empty() || v.chars().count() > 200 { return Err(bad(format!("{label} is required (up to 200 characters)"))); }
    }
    if q.ids.is_empty() { return Err(bad("Select at least one student")); }
    let month: u32 = q.leaving[5..7].parse().map_err(|_| bad("Invalid date"))?;
    let year: i64 = q.leaving[..4].parse().map_err(|_| bad("Invalid date"))?;
    let leaving_year = if month <= 5 { year - 1 } else { year };
    let _g = app.setup_lock.lock().await;
    let tx = app.db.begin().await.map_err(internal)?;
    let students = rows_of(&tx, "primary").await?;
    let current = records(&tx, &Row::from([("current".into(), "1".into())])).await?;
    let mut lists = HashMap::new();
    for k in ["mothertongue", "religion", "caste", "subcaste", "otherschool"] { for r in rows_of(&tx, k).await? { lists.insert(r["id"].clone(), r["name"].clone()); } }
    let name = |id: &str| lists.get(id).cloned().unwrap_or_default();
    for id in &q.ids {
        let s = students.iter().find(|s| &s["id"] == id).ok_or_else(|| bad("Student not found"))?;
        let c = current.iter().find(|r| &r["id"] == id).ok_or_else(|| bad("Class record not found"))?;
        if c["left"] == "1" { return Err((StatusCode::CONFLICT, format!("{}: certificate already generated", c["name"]))); }
        let mut d = s.clone();
        for (k, v) in [("tongue", name(&s["tongue"])), ("religion", name(&s["religion"])), ("cast", name(&s["cast"])), ("subcast", name(&s["subcast"])), ("last_school", name(&s["last_school"])),
            ("division", c["division"].clone()), ("studied_class", c["class"].clone()), ("dob_words", words(&s["dob"]).ok_or_else(|| bad("Invalid date of birth"))?), ("dob", dmy(&s["dob"])), ("admdate", dmy(&s["admdate"])),
            ("leaving", dmy(&q.leaving)), ("issue", dmy(&q.issue)), ("progress", q.progress.trim().into()), ("conduct", q.conduct.trim().into()),
            ("reason", q.reason.trim().to_uppercase()), ("remarks", q.remarks.trim().into()), ("studying", q.studying.trim().to_uppercase())] {
            d.insert(k.into(), v);
        }
        let sr = serial(&tx).await?;
        exec(&tx, "INSERT INTO lc (student, sr, data, leaving_year) VALUES (?, ?, ?, ?)",
            vec![id.clone().into(), sr.into(), serde_json::to_string(&d).map_err(internal)?.into(), leaving_year.into()]).await?;
    }
    tx.commit().await.map_err(internal)?;
    Ok(format!("{} certificate(s) generated", q.ids.len()))
}

struct Lc { sr: i64, data: Row, printed: i64, duplicates: i64, dup_sr: i64, dup_date: String, year: i64 }
async fn load<C: ConnectionTrait>(db: &C, id: &str) -> Result<Lc, Error> {
    let r = db.query_one_raw(sql("SELECT * FROM lc WHERE student = ?", vec![id.into()])).await.map_err(internal)?.ok_or((StatusCode::NOT_FOUND, "Certificate not found".to_string()))?;
    let n = |c: &str| r.try_get::<i64>("", c).map_err(internal);
    let data: String = r.try_get("", "data").map_err(internal)?;
    Ok(Lc { sr: n("sr")?, data: serde_json::from_str(&data).map_err(internal)?, printed: n("printed")?, duplicates: n("duplicates")?, dup_sr: n("dup_sr")?, dup_date: r.try_get("", "dup_date").map_err(internal)?, year: n("leaving_year")? })
}

pub async fn list(State(app): State<App>, h: HeaderMap) -> Result<Json<Vec<Row>>, Error> {
    role(&app, &h, EVERYONE).await?;
    let ids = app.db.query_all_raw(sql("SELECT student FROM lc ORDER BY sr DESC", vec![])).await.map_err(internal)?;
    let mut out = Vec::new();
    for r in ids {
        let id: String = r.try_get("", "student").map_err(internal)?;
        let l = load(&app.db, &id).await?;
        let d = &l.data;
        out.push(Row::from([("id".into(), id), ("sr".into(), l.sr.to_string()), ("prn".into(), d["prn"].clone()), ("name".into(), format!("{} {} {}", d["lname"], d["fname"], d["faname"])),
            ("leaving".into(), d["leaving"].clone()), ("year".into(), l.year.to_string()), ("printed".into(), l.printed.to_string()), ("duplicates".into(), l.duplicates.to_string())]));
    }
    Ok(Json(out))
}

/// Records a print: the first is the original, then up to five duplicates.
pub async fn print(State(app): State<App>, h: HeaderMap, Path(id): Path<String>) -> Result<StatusCode, Error> {
    role(&app, &h, WRITERS).await?;
    let _g = app.setup_lock.lock().await;
    let tx = app.db.begin().await.map_err(internal)?;
    let l = load(&tx, &id).await?;
    if l.printed == 0 {
        exec(&tx, "UPDATE lc SET printed = 1 WHERE student = ?", vec![id.into()]).await?;
    } else {
        if l.duplicates >= 5 { return Err(bad("Duplicate print limit reached")); }
        let sr = serial(&tx).await?;
        exec(&tx, "UPDATE lc SET duplicates = duplicates + 1, dup_sr = ?, dup_date = date('now','localtime') WHERE student = ?", vec![sr.into(), id.into()]).await?;
    }
    tx.commit().await.map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn reset(State(app): State<App>, h: HeaderMap, Path(id): Path<String>) -> Result<StatusCode, Error> {
    role(&app, &h, &[Role::Admin]).await?;
    exec(&app.db, "UPDATE lc SET printed = 0, duplicates = 0, dup_sr = 0, dup_date = '' WHERE student = ?", vec![id.into()]).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete(State(app): State<App>, h: HeaderMap, Path(id): Path<String>) -> Result<StatusCode, Error> {
    role(&app, &h, &[Role::Admin]).await?;
    exec(&app.db, "DELETE FROM lc WHERE student = ?", vec![id.into()]).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }

/// Printable certificate. Viewing it does not change the print count.
pub async fn view(State(app): State<App>, h: HeaderMap, Path(id): Path<String>) -> Result<Html<String>, Error> {
    role(&app, &h, EVERYONE).await?;
    let l = load(&app.db, &id).await?;
    let head = heading(&app.db).await?;
    let v = |k: &str| { let x = l.data.get(k).map(String::as_str).unwrap_or(""); if x.eq_ignore_ascii_case("NA") { String::new() } else { esc(x) } };
    let religion = ["religion", "cast", "subcast"].iter().map(|k| v(k)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" - ");
    let class = v("adm_class");
    let suffix = suffix(&class);
    let lines = [
        ("Student ID", v("saral_id")), ("Aadhar No.", v("aadhar")), ("Name of the pupil in Full", format!("{} {} {}", v("lname"), v("fname"), v("faname"))), ("Mother's Name", v("moname")),
        ("Nationality", v("nationality")), ("Mother Tongue", v("tongue")), ("Religion / Caste / SubCaste", religion), ("Place of Birth", v("pob")),
        ("Date of Birth", format!("{} ({})", v("dob"), v("dob_words"))), ("Last school attended", v("last_school")), ("Date of Admission", v("admdate")),
        ("Standard", format!("{class} {suffix} {} {}", v("admission_faculty"), v("division"))), ("Progress", v("progress")), ("Conduct", v("conduct")), ("Date of leaving school", v("leaving")),
        ("Standard in which studying and since when", v("studying")), ("Reason of leaving school", v("reason")), ("Remarks", v("remarks")),
    ];
    let body: String = lines.iter().enumerate().map(|(i, (k, x))| format!("<tr><td>{}) {k}</td><td><b>{x}</b></td></tr>", i + 1)).collect();
    let duplicate = if l.duplicates > 0 { format!("<p><b>DUPLICATE {} &middot; No. {} &middot; {}</b></p>", l.duplicates, l.dup_sr, dmy(&l.dup_date)) } else { String::new() };
    Ok(Html(format!("<!doctype html><meta charset=\"utf-8\"><title>Leaving Certificate</title><style>@page{{size:A4;margin:10mm}}body{{font:14px serif;color:#000;background:#fff;margin:0}}main{{border:2px solid #000;padding:14px}}header{{display:flex;gap:12px;align-items:center;text-align:center}}header div{{flex:1}}header img{{width:80px}}h2,h3,p{{margin:4px 0}}table{{width:100%;border-collapse:collapse}}td{{padding:5px 2px;border-bottom:1px dotted #999;vertical-align:top}}.c{{text-align:center}}footer{{display:flex;justify-content:space-between;margin-top:50px}}</style><main><p class=c><small>(See Rules 17 &amp; 32 in Chapter II, Section 11 of Grant in aid code)<br>No change in any entry is to be made except by the authority issuing the leaving certificate. Infringement of the rule will be punished with rustication.</small></p><hr>{head}<hr><h3 class=c>LEAVING CERTIFICATE</h3>{duplicate}<p>Sr. No.: <b>{}</b> &emsp; G.R. No.: <b>{}</b></p><table>{body}</table><p>Certified that the above information is in accordance with the School Register.</p><p>Date: {}</p><footer><span>Clerk</span><span>Principal</span></footer></main>",
        l.sr, v("prn"), v("issue"))))
}

fn suffix(class: &str) -> &'static str { match class { "1" => "st", "2" => "nd", "3" => "rd", _ => "th" } }

pub async fn bonafide_generate(State(app): State<App>, h: HeaderMap, Json(q): Json<BonafideRequest>) -> Result<String, Error> {
    role(&app, &h, WRITERS).await?;
    check_field(&Field { name: "issue", label: "Date of issue", max: 10, min: 0, required: true, input: "date" }, &q.issue).map_err(bad)?;
    if q.students.is_empty() { return Err(bad("Select at least one student")); }
    if q.purpose.chars().count() > 100 { return Err(bad("Purpose allows 100 characters")); }
    let tx = app.db.begin().await.map_err(internal)?;
    let students = rows_of(&tx, "primary").await?;
    let classes = records(&tx, &Row::new()).await?;
    for r in &q.students {
        let s = students.iter().find(|s| s["id"] == r.id).ok_or_else(|| bad("Student not found"))?;
        let c = classes.iter().find(|c| c["id"] == r.id && c["class"] == r.class).ok_or_else(|| bad("Class record not found"))?;
        let mut d = c.clone();
        for k in ["lname", "fname", "faname", "saral_id", "pob"] { d.insert(k.into(), s[k].clone()); }
        d.insert("dob".into(), dmy(&s["dob"]));
        d.insert("dob_words".into(), words(&s["dob"]).ok_or_else(|| bad("Invalid date of birth"))?);
        d.insert("issue".into(), dmy(&q.issue));
        d.insert("purpose".into(), q.purpose.trim().into());
        exec(&tx, "INSERT INTO bonafide (student, data) VALUES (?, ?)", vec![r.id.clone().into(), serde_json::to_string(&d).map_err(internal)?.into()]).await?;
    }
    tx.commit().await.map_err(internal)?;
    Ok(format!("{} bonafide certificate(s) generated", q.students.len()))
}

pub async fn bonafide_list(State(app): State<App>, h: HeaderMap) -> Result<Json<Vec<Row>>, Error> {
    role(&app, &h, EVERYONE).await?;
    let mut out = Vec::new();
    for r in app.db.query_all_raw(sql("SELECT id, data FROM bonafide ORDER BY id DESC", vec![])).await.map_err(internal)? {
        let data: String = r.try_get("", "data").map_err(internal)?;
        let mut d: Row = serde_json::from_str(&data).map_err(internal)?;
        d.insert("number".into(), r.try_get::<i64>("", "id").map_err(internal)?.to_string());
        out.push(d);
    }
    Ok(Json(out))
}

pub async fn bonafide_delete(State(app): State<App>, h: HeaderMap, Path(id): Path<i64>) -> Result<StatusCode, Error> {
    role(&app, &h, &[Role::Admin]).await?;
    exec(&app.db, "DELETE FROM bonafide WHERE id = ?", vec![id.into()]).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn image<C: ConnectionTrait>(db: &C, record: &str, kind: &str, width: u32) -> Result<String, Error> {
    let found = db.query_one_raw(sql("SELECT mime, data FROM files WHERE record_id = ? AND kind = ?", vec![record.into(), kind.into()])).await.map_err(internal)?;
    let Some(r) = found else { return Ok(String::new()) };
    let mime: String = r.try_get("", "mime").map_err(internal)?;
    let data: Vec<u8> = r.try_get("", "data").map_err(internal)?;
    Ok(format!("<img src=\"data:{mime};base64,{}\" style=\"width:{width}px\" alt=\"\">", base64::engine::general_purpose::STANDARD.encode(data)))
}
async fn photo<C: ConnectionTrait>(db: &C, student: &str) -> Result<String, Error> { image(db, student, "std_img", 80).await }

/// Certificate heading, built entirely from School Information.
pub(crate) async fn heading<C: ConnectionTrait>(db: &C) -> Result<String, Error> {
    let info = school(db).await?;
    let get = |k: &str| esc(info.get(k).map(String::as_str).unwrap_or("").trim());
    let join = |parts: &[(&str, &str)]| parts.iter().filter(|p| !get(p.1).is_empty()).map(|p| format!("{}{}", p.0, get(p.1))).collect::<Vec<_>>().join(", ");
    let lines = [
        join(&[("", "address"), ("", "village"), ("Tal. ", "taluka"), ("Dist. ", "district"), ("", "state")]),
        join(&[("Phone: ", "phone1"), ("", "phone2"), ("Email: ", "email_sch"), ("", "website")]),
        join(&[("UDISE No.: ", "udise"), ("Index No.: ", "indxNumber")]),
        {
            let doe = get("doe");
            let rest = join(&[("Board: ", "board"), ("Medium: ", "medium"), ("Reg. No.: ", "grn")]);
            if doe.is_empty() { rest } else { format!("{rest}, Established: {}", show_date(&doe)) }
        },
    ].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("<br>");
    Ok(format!("<header style=\"display:flex;gap:12px;align-items:center;text-align:center\">{}<div style=\"flex:1\">{}<h2>{}</h2>{lines}</div></header>", image(db, "school", "logo", 90).await?, get("orgName"), get("schName")))
}

async fn school<C: ConnectionTrait>(db: &C) -> Result<Row, Error> { Ok(rows_of(db, "school").await?.into_iter().next().unwrap_or_default()) }

pub(crate) const PAGE: &str = "<!doctype html><meta charset=\"utf-8\"><style>@page{size:A4;margin:12mm}body{font:16px serif;color:#000;background:#fff;margin:0;line-height:1.7}main{border:2px solid #000;padding:20px}h2,h3,p{margin:8px 0}.c{text-align:center}.r{display:flex;justify-content:space-between;align-items:center}.cards{display:grid;grid-template-columns:1fr 1fr;gap:10px;font-size:12px;line-height:1.4}.card{border:1px solid #000;padding:8px;break-inside:avoid}</style>";

pub async fn bonafide_view(State(app): State<App>, h: HeaderMap, Path(id): Path<i64>) -> Result<Html<String>, Error> {
    role(&app, &h, EVERYONE).await?;
    let r = app.db.query_one_raw(sql("SELECT student, data FROM bonafide WHERE id = ?", vec![id.into()])).await.map_err(internal)?.ok_or((StatusCode::NOT_FOUND, "Certificate not found".to_string()))?;
    let student: String = r.try_get("", "student").map_err(internal)?;
    let data: String = r.try_get("", "data").map_err(internal)?;
    let d: Row = serde_json::from_str(&data).map_err(internal)?;
    let head = heading(&app.db).await?;
    let v = |k: &str| esc(d.get(k).map(String::as_str).unwrap_or(""));
    let year: i64 = d["year"].parse().map_err(internal)?;
    let caste = ["religion", "caste", "subcaste"].iter().map(|k| v(k)).filter(|x| !x.is_empty() && x != "NA").collect::<Vec<_>>().join(" - ");
    let extra = [("Stream", v("admission_faculty")), ("Division", v("division"))].iter().filter(|x| !x.1.is_empty()).map(|x| format!(", {} {}", x.0, x.1)).collect::<String>();
    let purpose = if v("purpose").is_empty() { String::new() } else { format!("<p>Issued for: {}</p>", v("purpose")) };
    let class = v("class");
    Ok(Html(format!("{PAGE}<title>Bonafide Certificate</title><main>{head}<hr><h3 class=c>BONAFIDE AND CHARACTER CERTIFICATE</h3><div class=r><div>No.: {id}<br>G.R. No.: {}<br>Saral ID: {}<br>Date: {}</div>{}</div><p>This is to certify that Kumar / Kumari <b>{} {} {}</b> is / was a bonafide student of this school, studying in {class}{} standard{extra}, year {year}-{}. His / Her birth date on the General Register is <b>{}</b> ({}). His / Her place of birth is {} and he / she belongs to caste {caste}.</p><p>He / She is / was regular in attendance. To the best of my knowledge he / she bears a good moral character.</p>{purpose}<p style=\"text-align:right;margin-top:60px\">Head Master / Principal</p></main>",
        v("prn"), v("saral_id"), v("issue"), photo(&app.db, &student).await?, v("lname"), v("fname"), v("faname"), suffix(&class), year + 1, v("dob"), v("dob_words"), v("pob"))))
}

/// ID cards for the current students matching the filter (class, year, division).
pub async fn id_cards(State(app): State<App>, h: HeaderMap, Query(mut q): Query<Row>) -> Result<Html<String>, Error> {
    role(&app, &h, EVERYONE).await?;
    if q.get("type").is_none() {
        q.insert("current".into(), "1".into());
        q.insert("left".into(), "0".into());
    }
    let students = rows_of(&app.db, "primary").await?;
    let info = school(&app.db).await?;
    let get = |k: &str| esc(info.get(k).map(String::as_str).unwrap_or(""));
    let (name, address, phone) = (get("schName"), [get("address"), get("village"), get("taluka")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", "), get("phone1"));
    let logo = image(&app.db, "school", "logo", 40).await?;
    let mut cards = String::new();
    if q.get("type").is_some_and(|t| t == "staff") {
        let designations = rows_of(&app.db, "designation").await?;
        let mut staff = rows_of(&app.db, "staff").await?;
        staff.sort_by_key(|r| (r["lname"].to_lowercase(), r["fname"].to_lowercase()));
        for r in staff {
            let v = |k: &str| esc(&r[k]);
            let role = designations.iter().find(|d| d["id"] == r["designation"]).map(|d| esc(&d["name"])).unwrap_or_default();
            cards += &format!("<div class=card><div class=r>{logo}<div class=c><b>{name}</b><br>{address}<br>{phone}</div></div><hr><div class=r><div><b>{} {} {}</b><br>{role}<br>Staff ID {}<br>DOB {}<br>Blood group {}<br>Mobile {}<br>{}</div>{}</div><p style=\"text-align:right\">Principal</p></div>",
                v("lname"), v("fname"), v("faname"), v("empid"), dmy(&r["dob"]), v("bgroup"), v("mobile"), v("address"), photo(&app.db, &r["id"]).await?);
        }
        return Ok(Html(format!("{PAGE}<title>Staff ID Cards</title><div class=cards>{cards}</div>")));
    }
    for r in records(&app.db, &q).await? {
        let Some(s) = students.iter().find(|s| s["id"] == r["id"]) else { continue };
        let v = |x: &str| esc(x);
        cards += &format!("<div class=card><div class=r>{logo}<div class=c><b>{name}</b><br>{address}<br>{phone}</div></div><hr><div class=r><div><b>{}</b><br>Class {} {} {}<br>Roll No. {}<br>G.R. No. {}<br>DOB {}<br>Blood group {}<br>Mobile {}</div>{}</div></div>",
            v(&r["name"]), v(&r["class"]), v(&r["admission_faculty"]), v(&r["division"]), v(&r["rollno"]), v(&r["prn"]), dmy(&s["dob"]), v(&s["bgroup"]), v(&s["fa_mob"]), photo(&app.db, &r["id"]).await?);
    }
    Ok(Html(format!("{PAGE}<title>ID Cards</title><div class=cards>{cards}</div>")))
}

/// A consistent copy of the whole database, for administrators.
pub async fn backup(State(app): State<App>, h: HeaderMap) -> Result<impl IntoResponse, Error> {
    role(&app, &h, &[Role::Admin]).await?;
    let path = std::env::temp_dir().join(format!("lokseva-{}.db", uuid::Uuid::new_v4().simple()));
    exec(&app.db, "VACUUM INTO ?", vec![path.to_string_lossy().to_string().into()]).await?;
    let data = std::fs::read(&path).map_err(internal);
    let _ = std::fs::remove_file(&path);
    Ok(([(header::CONTENT_TYPE, "application/octet-stream"), (header::CONTENT_DISPOSITION, "attachment; filename=\"lokseva-backup.db\"")], data?))
}

fn counts(rows: &[Row]) -> (usize, usize, usize) {
    let distinct = |sex: Option<&str>| rows.iter().filter(|r| sex.is_none_or(|s| r["sex"] == s)).map(|r| &r["id"]).collect::<std::collections::HashSet<_>>().len();
    (distinct(Some("MALE")), distinct(Some("FEMALE")), distinct(None))
}

/// Printable class list in roll number order.
pub async fn class_list(State(app): State<App>, h: HeaderMap, Query(q): Query<Row>) -> Result<Html<String>, Error> {
    role(&app, &h, EVERYONE).await?;
    let found = records(&app.db, &q).await?;
    let (boys, girls, total) = counts(&found);
    let title = ["year", "class", "admission_faculty", "division"].iter().filter_map(|k| q.get(*k).filter(|v| !v.is_empty()).map(|v| format!("{}: {}", if *k == "admission_faculty" { "stream" } else { k }, esc(v)))).collect::<Vec<_>>().join(" &middot; ");
    let rows: String = found.iter().map(|r| format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{} {}</td></tr>", esc(&r["rollno"]), esc(&r["prn"]), esc(&r["name"]), esc(&r["sex"]), esc(&r["class"]), esc(&r["division"]))).collect();
    Ok(Html(format!("{PAGE}<title>Class List</title><style>table{{width:100%;border-collapse:collapse;font-size:13px}}td,th{{border:1px solid #000;padding:3px 6px;text-align:left}}thead{{display:table-header-group}}</style>{}<h3 class=c>STUDENT LIST</h3><p>{title}</p><table><thead><tr><th>Roll No.</th><th>G.R. No.</th><th>Name</th><th>Gender</th><th>Class</th></tr></thead><tbody>{rows}</tbody></table><p><b>Boys: {boys} &emsp; Girls: {girls} &emsp; Total: {total}</b></p>", heading(&app.db).await?)))
}

pub async fn set_rollnos(State(app): State<App>, h: HeaderMap, Json(items): Json<Vec<RollNo>>) -> Result<String, Error> {
    role(&app, &h, WRITERS).await?;
    let _g = app.setup_lock.lock().await;
    let tx = app.db.begin().await.map_err(internal)?;
    for i in &items {
        if !i.rollno.is_empty() && (i.rollno.len() > 6 || !i.rollno.chars().all(|c| c.is_ascii_digit()) || i.rollno.starts_with('0')) { return Err(bad("Roll numbers must be whole numbers from 1")); }
        let class: i64 = i.class.parse().map_err(|_| bad("Invalid class"))?;
        exec(&tx, "UPDATE enrolment SET rollno = ? WHERE student = ? AND class = ?", vec![i.rollno.clone().into(), i.id.clone().into(), class.into()]).await?;
        // The admission record holds the roll number of the admission class.
        exec(&tx, "UPDATE m_primary SET rollno = ? WHERE id = ? AND CAST(adm_class AS INTEGER) = ?", vec![i.rollno.clone().into(), i.id.clone().into(), class.into()]).await?;
    }
    for i in items.iter().filter(|i| !i.rollno.is_empty()) {
        let clash = tx.query_one_raw(sql("SELECT 1 FROM enrolment a JOIN enrolment b ON a.year = b.year AND a.class = b.class AND a.division = b.division AND a.rollno = b.rollno AND a.student <> b.student WHERE a.student = ? AND a.class = CAST(? AS INTEGER) AND b.student NOT IN (SELECT student FROM lc)",
            vec![i.id.clone().into(), i.class.clone().into()])).await.map_err(internal)?;
        if clash.is_some() { return Err((StatusCode::CONFLICT, format!("Roll number {} is used twice in one class and division", i.rollno))); }
    }
    tx.commit().await.map_err(internal)?;
    Ok(format!("{} roll number(s) saved", items.len()))
}

pub async fn brand(State(app): State<App>) -> Result<Json<Vec<Row>>, Error> {
    let info = school(&app.db).await?;
    let logo = app.db.query_one_raw(sql("SELECT 1 FROM files WHERE record_id = 'school' AND kind = 'logo'", vec![])).await.map_err(internal)?;
    Ok(Json(vec![Row::from([("name".into(), info.get("schName").cloned().unwrap_or_default()), ("logo".into(), if logo.is_some() { "1".into() } else { String::new() })])]))
}

/// Public, so that the sign-in page can show it.
pub async fn logo(State(app): State<App>) -> Result<impl IntoResponse, Error> {
    let r = app.db.query_one_raw(sql("SELECT mime, data FROM files WHERE record_id = 'school' AND kind = 'logo'", vec![])).await.map_err(internal)?.ok_or((StatusCode::NOT_FOUND, "No logo".to_string()))?;
    let mime: String = r.try_get("", "mime").map_err(internal)?;
    let data: Vec<u8> = r.try_get("", "data").map_err(internal)?;
    Ok(([(header::CONTENT_TYPE, mime)], data))
}

pub async fn put_logo(State(app): State<App>, h: HeaderMap, body: axum::body::Bytes) -> Result<StatusCode, Error> {
    role(&app, &h, WRITERS).await?;
    let mime = if body.starts_with(&[0xFF, 0xD8, 0xFF]) { "image/jpeg" } else if body.starts_with(b"\x89PNG") { "image/png" } else { return Err(bad("Only JPG or PNG files are accepted")) };
    if body.len() > 200 * 1024 { return Err(bad("Logo: maximum size is 200 KB")); }
    exec(&app.db, "INSERT OR REPLACE INTO files (record_id, kind, mime, data) VALUES ('school', 'logo', ?, ?)", vec![mime.into(), body.to_vec().into()]).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn scheme<C: ConnectionTrait>(db: &C, id: &str) -> Result<Row, Error> {
    rows_of(db, "scheme").await?.into_iter().find(|s| s["id"] == id).ok_or_else(|| bad("Choose a scholarship"))
}
fn eligible(s: &Row, student: &Row, category: &str) -> bool {
    let n = |v: &str| v.parse::<u8>().unwrap_or(0);
    (s["gender"] == "ALL" || s["gender"] == student["sex"]) && (category.is_empty() || student["category"] == category)
        && (n(&s["classfrom"])..=n(&s["classto"])).contains(&n(&student["class"]))
}
async fn candidates<C: ConnectionTrait>(db: &C, id: &str, year: &str) -> Result<(Row, Vec<Row>), Error> {
    let s = scheme(db, id).await?;
    if year.parse::<i64>().is_err() { return Err(bad("Choose an academic year")); }
    let category = rows_of(db, "category").await?.into_iter().find(|c| c["id"] == s["category"]).map(|c| c["name"].clone()).unwrap_or_default();
    let mut found = records(db, &Row::from([("year".into(), year.into()), ("left".into(), "0".into())])).await?;
    found.retain(|r| eligible(&s, r, &category));
    Ok((s, found))
}

pub async fn eligible_students(State(app): State<App>, h: HeaderMap, Query(q): Query<Row>) -> Result<Json<Vec<Row>>, Error> {
    role(&app, &h, EVERYONE).await?;
    let get = |k: &str| q.get(k).cloned().unwrap_or_default();
    Ok(Json(candidates(&app.db, &get("scheme"), &get("year")).await?.1))
}

pub async fn award(State(app): State<App>, h: HeaderMap, Json(a): Json<Award>) -> Result<String, Error> {
    role(&app, &h, WRITERS).await?;
    let _g = app.setup_lock.lock().await;
    let tx = app.db.begin().await.map_err(internal)?;
    let (s, found) = candidates(&tx, &a.scheme, &a.year).await?;
    if a.students.is_empty() { return Err(bad("Select at least one student")); }
    let number = |k: &str| s[k].parse::<i64>().map_err(internal);
    let mut added = 0;
    for id in &a.students {
        let r = found.iter().find(|r| &r["id"] == id).ok_or_else(|| bad("A selected student is not eligible"))?;
        let done = tx.execute_raw(sql("INSERT OR IGNORE INTO award (student, scheme, year, class, division, amount, months) VALUES (?, ?, CAST(? AS INTEGER), CAST(? AS INTEGER), ?, ?, ?)",
            vec![id.clone().into(), a.scheme.clone().into(), a.year.clone().into(), r["class"].clone().into(), r["division"].clone().into(), number("amount")?.into(), number("months")?.into()])).await.map_err(internal)?;
        added += done.rows_affected();
    }
    tx.commit().await.map_err(internal)?;
    Ok(format!("{added} added, {} already had this scholarship", a.students.len() as u64 - added))
}

async fn awarded<C: ConnectionTrait>(db: &C, q: &Row) -> Result<Vec<Row>, Error> {
    let students: HashMap<String, Row> = records(db, &Row::from([("current".into(), "1".into())])).await?.into_iter().map(|r| (r["id"].clone(), r)).collect();
    let schemes = rows_of(db, "scheme").await?;
    let mut out = Vec::new();
    for a in db.query_all_raw(sql("SELECT * FROM award ORDER BY year DESC, class, division, id", vec![])).await.map_err(internal)? {
        let text = |c: &str| a.try_get::<String>("", c).map_err(internal);
        let n = |c: &str| a.try_get::<i64>("", c).map_err(internal);
        let (student, scheme) = (text("student")?, text("scheme")?);
        let Some(s) = students.get(&student) else { continue };
        let row: Row = [("id", n("id")?.to_string()), ("scheme", scheme.clone()), ("scholarship", schemes.iter().find(|x| x["id"] == scheme).map(|x| x["name"].clone()).unwrap_or_default()),
            ("year", n("year")?.to_string()), ("class", n("class")?.to_string()), ("division", text("division")?), ("prn", s["prn"].clone()), ("name", s["name"].clone()), ("sex", s["sex"].clone()),
            ("amount", n("amount")?.to_string()), ("months", n("months")?.to_string()), ("total", (n("amount")? * n("months")?).to_string())].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        if ["scheme", "year", "class"].iter().all(|k| q.get(*k).is_none_or(|v| v.is_empty() || &row[*k] == v)) { out.push(row); }
    }
    Ok(out)
}

pub async fn awards(State(app): State<App>, h: HeaderMap, Query(q): Query<Row>) -> Result<Json<Vec<Row>>, Error> {
    role(&app, &h, EVERYONE).await?;
    Ok(Json(awarded(&app.db, &q).await?))
}

pub async fn awards_export(State(app): State<App>, h: HeaderMap, Query(q): Query<Row>) -> Result<impl IntoResponse, Error> {
    role(&app, &h, EVERYONE).await?;
    let columns = ["scholarship", "year", "class", "division", "prn", "name", "sex", "amount", "months", "total"];
    let mut book = rust_xlsxwriter::Workbook::new();
    let sheet = book.add_worksheet();
    for (c, t) in columns.iter().enumerate() { sheet.write_string(0, c as u16, t.to_uppercase()).map_err(internal)?; }
    let found = awarded(&app.db, &q).await?;
    let mut sum = 0u64;
    for (n, r) in found.iter().enumerate() {
        sum += r["total"].parse::<u64>().unwrap_or(0);
        for (c, k) in columns.iter().enumerate() { sheet.write_string(n as u32 + 1, c as u16, &r[*k]).map_err(internal)?; }
    }
    sheet.write_string(found.len() as u32 + 2, 0, format!("Grand total: {sum}")).map_err(internal)?;
    let data = book.save_to_buffer().map_err(internal)?;
    Ok(([(header::CONTENT_TYPE, "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"), (header::CONTENT_DISPOSITION, "attachment; filename=\"scholarships.xlsx\"")], data))
}

pub async fn award_delete(State(app): State<App>, h: HeaderMap, Path(id): Path<i64>) -> Result<StatusCode, Error> {
    role(&app, &h, &[Role::Admin]).await?;
    exec(&app.db, "DELETE FROM award WHERE id = ?", vec![id.into()]).await?;
    Ok(StatusCode::NO_CONTENT)
}
