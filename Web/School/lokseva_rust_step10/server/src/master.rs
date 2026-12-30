use axum::{body::Bytes, extract::{Path, Query, State}, http::{header, HeaderMap, StatusCode}, response::IntoResponse, Json};
use calamine::Reader;
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, DbErr, Statement, TransactionTrait, Value};
use shared::*;
use crate::{auth::{current, internal, Error}, App};

// Table and column names come only from the static MASTERS list; all user values are bound.
pub async fn migrate(db: &DatabaseConnection) -> Result<(), DbErr> {
    for m in MASTERS {
        let cols: String = m.fields.iter().map(|f| format!(", \"{}\" TEXT NOT NULL DEFAULT ''", f.name)).collect();
        db.execute_unprepared(&format!("CREATE TABLE IF NOT EXISTS m_{} (id TEXT PRIMARY KEY{cols})", m.key)).await?;
        // Add columns introduced since the database was created.
        let found = db.query_all_raw(sql(format!("SELECT name FROM pragma_table_info('m_{}')", m.key), vec![])).await?;
        let have: Vec<String> = found.iter().filter_map(|r| r.try_get("", "name").ok()).collect();
        for f in m.fields.iter().filter(|f| !have.iter().any(|h| h == f.name)) {
            db.execute_unprepared(&format!("ALTER TABLE m_{} ADD COLUMN \"{}\" TEXT NOT NULL DEFAULT ''", m.key, f.name)).await?;
        }
    }
    db.execute_unprepared("CREATE TABLE IF NOT EXISTS files (record_id TEXT NOT NULL, kind TEXT NOT NULL, mime TEXT NOT NULL, data BLOB NOT NULL, PRIMARY KEY (record_id, kind))").await?;
    Ok(())
}

fn sql(q: String, v: Vec<String>) -> Statement { Statement::from_sql_and_values(DbBackend::Sqlite, q, v.into_iter().map(Value::from)) }
fn bad(m: impl Into<String>) -> Error { (StatusCode::BAD_REQUEST, m.into()) }
fn find(key: &str) -> Result<&'static Master, Error> { master(key).ok_or((StatusCode::NOT_FOUND, "Unknown list".into())) }

pub async fn role(app: &App, h: &HeaderMap, allowed: &[Role]) -> Result<(), Error> {
    let u = current(app, h).await?;
    if Role::parse(&u.role).is_some_and(|r| allowed.contains(&r)) { Ok(()) } else { Err((StatusCode::FORBIDDEN, "Not allowed".into())) }
}

async fn rows<C: ConnectionTrait>(db: &C, m: &Master) -> Result<Vec<Row>, Error> {
    let q = format!("SELECT * FROM m_{} ORDER BY \"{}\" COLLATE NOCASE", m.key, m.fields[0].name);
    let found = db.query_all_raw(sql(q, vec![])).await.map_err(internal)?;
    found.iter().map(|r| {
        std::iter::once("id").chain(m.fields.iter().map(|f| f.name))
            .map(|c| Ok((c.to_string(), r.try_get::<String>("", c).map_err(internal)?))).collect()
    }).collect()
}

pub async fn rows_of<C: ConnectionTrait>(db: &C, key: &str) -> Result<Vec<Row>, Error> { rows(db, find(key)?).await }

/// Lists referenced by this one, by key.
async fn refs<C: ConnectionTrait>(db: &C, m: &Master) -> Result<std::collections::HashMap<&'static str, Vec<Row>>, Error> {
    let mut out = std::collections::HashMap::new();
    for f in m.fields { if let Some(k) = f.input.strip_prefix("ref:") { out.insert(k, rows_of(db, k).await?); } }
    Ok(out)
}

async fn write<C: ConnectionTrait>(db: &C, m: &Master, id: Option<&str>, input: &Row) -> Result<(), Error> {
    let row = validate(m, input).map_err(bad)?;
    let all = rows(db, m).await?;
    let id = match id {
        Some(i) if !all.iter().any(|r| r["id"] == i) => return Err((StatusCode::NOT_FOUND, "Record not found".into())),
        Some(i) => Some(i.to_string()),
        None if m.single => all.first().map(|r| r["id"].clone()),
        None => None,
    };
    let eq = |r: &Row, c: &str| !row[c].is_empty() && r[c].to_lowercase() == row[c].to_lowercase();
    for other in all.iter().filter(|r| Some(&r["id"]) != id.as_ref()) {
        let clash = if m.each { m.unique.iter().copied().find(|c| eq(other, c)) }
            else if !m.unique.is_empty() && m.unique.iter().all(|c| eq(other, c)) { Some(m.unique[0]) } else { None };
        if let Some(c) = clash {
            let label = m.fields.iter().find(|f| f.name == c).map(|f| f.label).unwrap_or(c);
            return Err((StatusCode::CONFLICT, format!("{label} {} already exists", row[c])));
        }
    }
    for f in m.fields {
        if let Some(k) = f.input.strip_prefix("ref:") {
            if !row[f.name].is_empty() && !rows_of(db, k).await?.iter().any(|r| r["id"] == row[f.name]) { return Err(bad(format!("Unknown {}", f.label))); }
        }
    }
    let names: Vec<_> = m.fields.iter().map(|f| format!("\"{}\"", f.name)).collect();
    let mut values: Vec<String> = m.fields.iter().map(|f| row[f.name].clone()).collect();
    let q = if let Some(i) = id {
        values.push(i);
        format!("UPDATE m_{} SET {} WHERE id = ?", m.key, names.iter().map(|n| format!("{n} = ?")).collect::<Vec<_>>().join(", "))
    } else {
        values.push(uuid::Uuid::new_v4().to_string());
        format!("INSERT INTO m_{} ({}, id) VALUES ({})", m.key, names.join(", "), vec!["?"; values.len()].join(", "))
    };
    let saved = values[values.len() - 1].clone(); // the id is bound last
    let class_keys = ["adm_class", "admyear", "division", "rollno"];
    // Editing other details must not overwrite later class changes or assigned roll numbers.
    let class_changed = m.key == "primary" && all.iter().find(|r| r["id"] == saved).is_none_or(|old| class_keys.iter().any(|k| old[*k] != row[*k]));
    if class_changed && !row["rollno"].is_empty() {
        let taken = db.query_one_raw(sql("SELECT 1 FROM enrolment WHERE class = CAST(? AS INTEGER) AND year = CAST(? AS INTEGER) AND division = ? AND rollno = ? AND student <> ? AND student NOT IN (SELECT student FROM lc)".into(),
            vec![row["adm_class"].clone(), row["admyear"].clone(), row["division"].clone(), row["rollno"].clone(), saved.clone()])).await.map_err(internal)?;
        if taken.is_some() { return Err((StatusCode::CONFLICT, format!("Roll number {} is already used in this class", row["rollno"]))); }
    }
    db.execute_raw(sql(q, values)).await.map_err(internal)?;
    if class_changed {
        // Keep the class record in step until the student has been promoted.
        let studied = db.query_all_raw(sql("SELECT class FROM enrolment WHERE student = ?".into(), vec![saved.clone()])).await.map_err(internal)?;
        if studied.len() < 2 {
            db.execute_raw(sql("DELETE FROM enrolment WHERE student = ?".into(), vec![saved.clone()])).await.map_err(internal)?;
            db.execute_raw(sql("INSERT INTO enrolment (student, class, year, division, rollno) VALUES (?, CAST(? AS INTEGER), CAST(? AS INTEGER), ?, ?)".into(),
                vec![saved, row["adm_class"].clone(), row["admyear"].clone(), row["division"].clone(), row["rollno"].clone()])).await.map_err(internal)?;
        }
    }
    Ok(())
}

pub async fn list(State(app): State<App>, h: HeaderMap, Path(k): Path<String>) -> Result<Json<Vec<Row>>, Error> {
    current(&app, &h).await?;
    Ok(Json(rows(&app.db, find(&k)?).await?))
}
pub async fn add(State(app): State<App>, h: HeaderMap, Path(k): Path<String>, Json(r): Json<Row>) -> Result<StatusCode, Error> {
    role(&app, &h, &[Role::Admin, Role::Clerk]).await?;
    let _g = app.setup_lock.lock().await;
    write(&app.db, find(&k)?, None, &r).await?;
    Ok(StatusCode::CREATED)
}
pub async fn edit(State(app): State<App>, h: HeaderMap, Path((k, id)): Path<(String, String)>, Json(r): Json<Row>) -> Result<StatusCode, Error> {
    role(&app, &h, &[Role::Admin, Role::Clerk]).await?;
    let _g = app.setup_lock.lock().await;
    write(&app.db, find(&k)?, Some(&id), &r).await?;
    Ok(StatusCode::NO_CONTENT)
}
pub async fn remove(State(app): State<App>, h: HeaderMap, Path((k, id)): Path<(String, String)>) -> Result<StatusCode, Error> {
    role(&app, &h, &[Role::Admin]).await?;
    let m = find(&k)?;
    // same as on_delete=SET_NULL
    let target = format!("ref:{}", m.key);
    for other in MASTERS {
        for f in other.fields.iter().filter(|f| f.input == target) {
            app.db.execute_raw(sql(format!("UPDATE m_{} SET \"{}\" = '' WHERE \"{}\" = ?", other.key, f.name, f.name), vec![id.clone()])).await.map_err(internal)?;
        }
    }
    for table in ["enrolment", "lc", "bonafide", "attendance", "award"] {
        app.db.execute_raw(sql(format!("DELETE FROM {table} WHERE student = ?"), vec![id.clone()])).await.map_err(internal)?;
    }
    if m.key == "scheme" { app.db.execute_raw(sql("DELETE FROM award WHERE scheme = ?".into(), vec![id.clone()])).await.map_err(internal)?; }
    app.db.execute_raw(sql("DELETE FROM files WHERE record_id = ?".into(), vec![id.clone()])).await.map_err(internal)?;
    app.db.execute_raw(sql(format!("DELETE FROM m_{} WHERE id = ?", m.key), vec![id])).await.map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn export(State(app): State<App>, h: HeaderMap, Path(k): Path<String>, Query(query): Query<Row>) -> Result<impl IntoResponse, Error> {
    current(&app, &h).await?;
    let m = find(&k)?;
    let lookup = refs(&app.db, m).await?;
    let mut book = rust_xlsxwriter::Workbook::new();
    let sheet = book.add_worksheet();
    for (c, f) in m.fields.iter().enumerate() { sheet.write_string(0, c as u16, f.label).map_err(internal)?; }
    let year = query.get("year").filter(|y| !y.is_empty());
    let data = rows(&app.db, m).await?;
    for (n, row) in data.iter().filter(|r| year.is_none_or(|y| r.get("admyear") == Some(y))).enumerate() {
        for (c, f) in m.fields.iter().enumerate() {
            let v = &row[f.name];
            let text = match f.input.strip_prefix("ref:") { Some(k) => lookup[k].iter().find(|x| &x["id"] == v).map(|x| x["name"].as_str()).unwrap_or(""), None if f.input == "date" => &show_date(v), None => v };
            sheet.write_string(n as u32 + 1, c as u16, text).map_err(internal)?;
        }
    }
    let data = book.save_to_buffer().map_err(internal)?;
    Ok(([(header::CONTENT_TYPE, "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet".to_string()),
         (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{}.xlsx\"", m.key))], data))
}

/// All rows are saved, or none.
pub async fn import(State(app): State<App>, h: HeaderMap, Path(k): Path<String>, body: Bytes) -> Result<String, Error> {
    role(&app, &h, &[Role::Admin, Role::Clerk]).await?;
    let m = find(&k)?;
    if !m.import { return Err(bad("Import is not available for this list")); }
    let _g = app.setup_lock.lock().await;
    let mut book = calamine::open_workbook_auto_from_rs(std::io::Cursor::new(body.to_vec())).map_err(|_| bad("Not a readable Excel file"))?;
    let range = book.worksheet_range_at(0).ok_or_else(|| bad("Empty workbook"))?.map_err(|_| bad("Cannot read sheet"))?;
    let mut lines = range.rows().map(|r| r.iter().map(|c| c.to_string().trim().to_string()).collect::<Vec<_>>());
    let head = lines.next().unwrap_or_default();
    if head.len() < m.fields.len() || !m.fields.iter().zip(&head).all(|(f, t)| f.label.eq_ignore_ascii_case(t)) { return Err(bad("Invalid header")); }
    let lookup = refs(&app.db, m).await?;
    let tx = app.db.begin().await.map_err(internal)?;
    let mut count = 0;
    for (n, line) in lines.enumerate() {
        if line.iter().all(|c| c.is_empty()) { continue; }
        let mut row = Row::new();
        for (f, v) in m.fields.iter().zip(line) {
            let v = match f.input.strip_prefix("ref:") {
                Some(k) if !v.is_empty() => lookup[k].iter().find(|x| x["name"].eq_ignore_ascii_case(&v)).map(|x| x["id"].clone())
                    .ok_or_else(|| bad(format!("Row {}: unknown {} {v}", n + 2, f.label)))?,
                // Excel stores real date cells as a day number.
                _ if f.input == "date" => v.parse::<f64>().ok().map(serial_date).unwrap_or(v),
                _ => v,
            };
            row.insert(f.name.into(), v);
        }
        write(&tx, m, None, &row).await.map_err(|(s, e)| (s, format!("Row {}: {e}", n + 2)))?;
        count += 1;
    }
    tx.commit().await.map_err(internal)?;
    Ok(format!("{count} records imported"))
}

pub async fn put_file(State(app): State<App>, h: HeaderMap, Path((id, kind)): Path<(String, String)>, body: Bytes) -> Result<StatusCode, Error> {
    role(&app, &h, &[Role::Admin, Role::Clerk]).await?;
    let (_, label, kb) = DOCUMENTS.iter().find(|d| d.0 == kind).ok_or_else(|| bad("Unknown document"))?;
    let mime = if body.starts_with(&[0xFF, 0xD8, 0xFF]) { "image/jpeg" } else if body.starts_with(b"\x89PNG") { "image/png" } else { return Err(bad("Only JPG or PNG files are accepted")) };
    if body.len() > kb * 1024 { return Err(bad(format!("{label}: maximum size is {kb} KB"))); }
    let student = rows_of(&app.db, "primary").await?.iter().any(|r| r["id"] == id);
    let staff = kind == "std_img" && rows_of(&app.db, "staff").await?.iter().any(|r| r["id"] == id);
    if !student && !staff { return Err(bad("Record not found")); }
    app.db.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite, "INSERT OR REPLACE INTO files (record_id, kind, mime, data) VALUES (?, ?, ?, ?)",
        [Value::from(id), Value::from(kind), Value::from(mime.to_string()), Value::from(body.to_vec())])).await.map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_file(State(app): State<App>, h: HeaderMap, Path((id, kind)): Path<(String, String)>) -> Result<impl IntoResponse, Error> {
    current(&app, &h).await?;
    let found = app.db.query_one_raw(sql("SELECT mime, data FROM files WHERE record_id = ? AND kind = ?".into(), vec![id, kind])).await.map_err(internal)?
        .ok_or((StatusCode::NOT_FOUND, "No file uploaded".to_string()))?;
    let mime: String = found.try_get("", "mime").map_err(internal)?;
    let data: Vec<u8> = found.try_get("", "data").map_err(internal)?;
    Ok(([(header::CONTENT_TYPE, mime)], data))
}

fn serial_date(n: f64) -> String {
    let z = n as i64 - 25569 + 719468; // 25569 = 1970-01-01 as an Excel day number
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:02}-{m:02}-{:04}", doy - (153 * mp + 2) / 5 + 1, yoe + era * 400 + i64::from(m <= 2))
}
