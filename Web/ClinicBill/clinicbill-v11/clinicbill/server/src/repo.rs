//! Data access. Identifiers come from the static whitelist; values are always bound.
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, DbErr, FromQueryResult, JsonValue, Statement, Value};
use shared::Resource;

/// Writes `?` placeholders as `$n` on PostgreSQL. SQL here never has `?` in a literal.
fn stmt(db: &DatabaseConnection, sql: impl Into<String>, v: Vec<Value>) -> Statement {
    let (backend, mut sql) = (db.get_database_backend(), sql.into());
    if backend == DbBackend::Postgres {
        let mut n = 0;
        sql = sql.chars().map(|c| if c == '?' { n += 1; format!("${n}") } else { c.to_string() }).collect();
    }
    Statement::from_sql_and_values(backend, sql, v)
}
pub async fn connect(url: &str) -> Result<DatabaseConnection, DbErr> {
    let db = Database::connect(url).await?;
    for sql in include_str!("schema.sql").split(';').filter(|s| !s.trim().is_empty()) {
        db.execute_unprepared(sql).await?;
    }
    // Adds columns to databases made by earlier versions; fails harmlessly if present.
    for c in ["opd_type", "opd_no", "ipd_no", "doctor"] {
        let _ = db.execute_unprepared(&format!("ALTER TABLE bills ADD COLUMN {c} TEXT NOT NULL DEFAULT ''")).await;
    }
    for c in ["specialization", "mobile", "emergency_mobile", "address"] {
        let _ = db.execute_unprepared(&format!("ALTER TABLE doctors ADD COLUMN {c} TEXT NOT NULL DEFAULT ''")).await;
    }
    Ok(db)
}
fn cols(r: &Resource) -> String {
    let extra = if r.name == "bills" { ",patient_name,subtotal_paise,total_paise,(SELECT regi_no FROM patients p WHERE p.id=bills.patient_id) AS regi_no,(SELECT mobile FROM patients p WHERE p.id=bills.patient_id) AS mobile,(SELECT address FROM patients p WHERE p.id=bills.patient_id) AS address" } else { "" };
    format!("id,{}{extra}", r.fields.join(","))
}
pub async fn list(db: &DatabaseConnection, r: &Resource, q: &str, page: u32) -> Result<Vec<JsonValue>, DbErr> {
    let mut hay = r.fields.join("||' '||");
    if r.name == "bills" { hay.push_str("||' '||patient_name"); }
    let sql = format!("SELECT {} FROM {} WHERE lower({hay}) LIKE lower(?) ORDER BY {}, id LIMIT 50 OFFSET ?", cols(r), r.name, r.fields[0]);
    JsonValue::find_by_statement(stmt(db, sql, vec![format!("%{}%", q.replace(['%', '_'], "")).into(), (i64::from(page) * 50).into()])).all(db).await
}
pub async fn service(db: &DatabaseConnection, id: &str) -> Result<Option<(String, i64)>, DbErr> {
    let row = db.query_one_raw(stmt(db, "SELECT name, price_paise FROM services WHERE id = ?", vec![id.into()])).await?;
    row.map(|r| Ok((r.try_get("", "name")?, r.try_get("", "price_paise")?))).transpose()
}
pub async fn patient_name(db: &DatabaseConnection, id: &str) -> Result<Option<String>, DbErr> {
    let row = db.query_one_raw(stmt(db, "SELECT name FROM patients WHERE id = ?", vec![id.into()])).await?;
    row.map(|r| r.try_get("", "name")).transpose()
}
pub async fn stats(db: &DatabaseConnection) -> Result<Vec<JsonValue>, DbErr> {
    let sql = "SELECT (SELECT COUNT(*) FROM patients) AS patients, (SELECT COUNT(*) FROM appointments) AS appointments, (SELECT COUNT(*) FROM bills) AS bills";
    let rows = db.query_all_raw(stmt(db, sql, vec![])).await?;
    rows.iter().map(|r| Ok(serde_json::json!({ "patients": r.try_get::<i64>("", "patients")?, "appointments": r.try_get::<i64>("", "appointments")?, "bills": r.try_get::<i64>("", "bills")? }))).collect()
}
/// Insert when `new`, otherwise update. Returns false if nothing changed.
pub async fn save(db: &DatabaseConnection, table: &str, id: &str, data: Vec<(&str, Value)>, new: bool) -> Result<bool, DbErr> {
    let names: Vec<&str> = data.iter().map(|d| d.0).collect();
    let mut vals: Vec<Value> = data.into_iter().map(|d| d.1).collect();
    vals.push(id.into());
    let sql = if new {
        format!("INSERT INTO {table} ({},id) VALUES ({}?)", names.join(","), "?,".repeat(names.len()))
    } else {
        format!("UPDATE {table} SET {}=? WHERE id=?", names.join("=?,"))
    };
    Ok(db.execute_raw(stmt(db, sql, vals)).await?.rows_affected() == 1)
}
pub async fn delete(db: &DatabaseConnection, table: &str, id: &str) -> Result<bool, DbErr> {
    Ok(db.execute_raw(stmt(db, format!("DELETE FROM {table} WHERE id=?"), vec![id.into()])).await?.rows_affected() == 1)
}
pub async fn report(db: &DatabaseConnection, from: &str, to: &str) -> Result<Vec<JsonValue>, DbErr> {
    let sql = "SELECT bill_type, COUNT(*) AS bills, CAST(SUM(total_paise) AS BIGINT) AS total_paise FROM bills WHERE date BETWEEN ? AND ? GROUP BY bill_type";
    let rows = db.query_all_raw(stmt(db, sql, vec![from.into(), to.into()])).await?;
    rows.iter().map(|r| Ok(serde_json::json!({ "bill_type": r.try_get::<String>("", "bill_type")?, "bills": r.try_get::<i64>("", "bills")?, "total_paise": r.try_get::<i64>("", "total_paise")? }))).collect()
}
pub async fn query(db: &DatabaseConnection, sql: &str, v: Vec<Value>) -> Result<Vec<JsonValue>, DbErr> {
    JsonValue::find_by_statement(stmt(db, sql, v)).all(db).await
}
pub async fn exec(db: &DatabaseConnection, sql: &str, v: Vec<Value>) -> Result<u64, DbErr> {
    Ok(db.execute_raw(stmt(db, sql, v)).await?.rows_affected())
}
/// Atomically takes the next number; numbers are never reused.
pub async fn next_no(db: &DatabaseConnection, name: &str) -> Result<i64, DbErr> {
    let sql = "INSERT INTO counters (name, value) VALUES (?, 1) ON CONFLICT (name) DO UPDATE SET value = counters.value + 1 RETURNING value";
    db.query_one_raw(stmt(db, sql, vec![name.into()])).await?.ok_or(DbErr::Custom("no counter".into()))?.try_get("", "value")
}
pub async fn peek_no(db: &DatabaseConnection, name: &str) -> Result<i64, DbErr> {
    let row = db.query_one_raw(stmt(db, "SELECT value FROM counters WHERE name = ?", vec![name.into()])).await?;
    Ok(row.map(|r| r.try_get::<i64>("", "value")).transpose()?.unwrap_or(0) + 1)
}
