# ClinicBill
`server/` REST API, `ui/` Dioxus web, `shared/` rules. Compiled with Rust 1.100.1; Dioxus 0.7.12 (Git tag).

## Single-file release
Run `build.bat`, then copy `dist\\clinicbill.exe` to its own folder and start it. It creates `.env` and `clinic.db` beside itself and asks for the admin password on first run. To keep existing data, copy `clinic.db` there first.

## Run
Windows: double-click `run.bat` after installing the tools in step 1. Manual steps:
1. Install rustup and `cargo install --git https://github.com/DioxusLabs/dioxus --tag v0.7.12 dioxus-cli --locked`.
2. `cp .env.example .env`, set `ADMIN_PASSWORD`.
3. `cargo test -p shared`
4. `cargo run --release -p server`
5. In `ui/`: `dx serve --port 8080`
6. Open http://127.0.0.1:8080

## API (`/api/v1`)
- `POST /login` `{"username","password"}` returns `{"token"}`; send `Authorization: Bearer <token>`; `POST /logout`.
- `GET|POST /{resource}?q=&page=`, `PUT|DELETE /{resource}/{id}`; resources: patients, services, appointments, bills.
- All request values are strings. Money is in paise. Bill totals are computed by the server. Bill `items` is `serviceId:qty,...`; `discount_type` is `percent` or `amount` (paise). `GET /stats` gives counts.
- `GET /reports?from=YYYY-MM-DD&to=YYYY-MM-DD`

## Production
Serve both over HTTPS behind a reverse proxy that adds rate limiting, HSTS and CSP / frame-ancestors headers for the UI. Set `UI_ORIGIN`; build UI with `API_URL=https://host/api/v1 dx build --release`. Commit Cargo.lock, run `cargo audit`, back up the database.

## Accounts
First start creates `admin` with `ADMIN_PASSWORD`. Staff cannot delete, import or manage users. Forgotten passwords are reset by an admin.

## PostgreSQL
Set `DATABASE_URL=postgres://user:pass@host/clinic`. Existing SQLite data is not copied to PostgreSQL automatically.

## Excel
Import reads the first sheet, skips the header, and expects the export's column order. Service prices are in paise (rupees x 100).

## Old data
Start the server once, stop it, then `python3 migrate/migrate.py old/db.sqlite3 clinic.db old/media`. Check totals against the old app.

## Upgrading
Delete a `clinic.db` made by an earlier version.
