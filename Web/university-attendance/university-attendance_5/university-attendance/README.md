# University attendance and leave (Phase 1, first build)

Stack: Rust 1.100.1, Dioxus 0.7.10, Axum 0.8, SeaORM 2.0.4, SQLite, Tailwind CSS 4.

## Layout
- `server/src/domain.rs` business rules (geofence, leave days, quotas)
- `server/src/data.rs` entities and schema (UUID keys)
- `server/src/api.rs` REST API, login, permissions
- `web/src/main.rs` sidebar layout and menu; `pages.rs` pages; `ui.rs` reusable components and API client

## Set up
    rustup show                      # installs the toolchain in rust-toolchain.toml
    cargo install dioxus-cli --version 0.7.10 --locked
    cp .env.example .env             # edit: admin login and campus coordinates

## Develop (two terminals, from the project root)
    . ./.env && cargo run -p server
    cd web && dx serve               # open http://localhost:8080

## Test
    cargo test -p server

## Production
    (cd web && dx build --release --platform web)
    cargo build --release -p server
    . ./.env && COOKIE_SECURE=true ./target/release/server
Run from the project root (or set STATIC_DIR). Listens on 127.0.0.1:3000 (BIND).
Put an HTTPS reverse proxy (Nginx or Caddy) in front: phones only share location over HTTPS.
Back up the database regularly.

## API
POST /api/login, /api/logout, /api/punch, /api/leaves, /api/leaves/{id}, /api/users; GET /api/dashboard.
Authentication is the `sid` cookie.

## PostgreSQL (not tested yet)
Set DATABASE_URL=postgres://user:password@host/payroll. Tables are created on start.
Existing SQLite data is not copied, and there are no versioned migrations yet.

## Attendance, leave and closing
Employees see any month from joining to now. Admins assign departments and joining dates, add holidays,
leave rules and manual attendance, close finished months (CSV frozen) and read the audit log.
WEEKLY_OFF defaults to Sun. A changed quota applies to balances not yet credited; use an adjustment otherwise.

## Shifts, categories, campuses, import
Defaults: 09:30 to 17:30, 15 minutes grace, under 6 hours is a half day. Admins change these per category.
Payable days = present + on duty + paid leave + holidays + weekly offs + half of half days.
Missing check-outs, unpaid leave and absences are not payable. Import lines: name,email,password,role,department,category,joining date.

## Before going live
1. Serve over HTTPS only, with COOKIE_SECURE=true.
2. Back up daily and test a restore (SQLite: stop the server and copy payroll.db; PostgreSQL: pg_dump).
3. Pilot with one department and check payable days by hand.
4. Get an independent security test.

## Dates, passwords and migrations
Dates are shown and typed as DD-MM-YYYY (months as MM-YYYY), including CSV import. The database and API
keep ISO YYYY-MM-DD so that sorting and date ranges work.
New and reset passwords must be changed at the next sign-in.
Migrations (`server/src/migration.rs`) run at start-up and are recorded in `seaql_migrations`.
Back up the database before upgrading.

## Nginx (HTTPS and rate limiting)
    limit_req_zone $binary_remote_addr zone=app:10m rate=20r/s;   # campus users may share one IP
    server {
        listen 443 ssl; server_name hr.example.edu;
        ssl_certificate /etc/ssl/hr.crt; ssl_certificate_key /etc/ssl/hr.key;
        client_max_body_size 256k; client_body_timeout 10s; client_header_timeout 10s;
        location / { limit_req zone=app burst=200 nodelay; proxy_read_timeout 60s; proxy_pass http://127.0.0.1:3000; }
    }
    server { listen 80; server_name hr.example.edu; return 301 https://$host$request_uri; }

## Not built
Passkeys, two-step login, campus network check, biometric import (postponed). Email notifications,
multi-level approval chains, guest lecture session records, bulk attendance upload,
separate HR role, native Android app.
