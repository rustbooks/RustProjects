# File Editor (Dioxus 0.7, SeaORM 2, Rust)

## Structure
- `src/core.rs`: business logic (languages, counting). No I/O.
- `src/model.rs`: the document type.
- `src/data.rs`: SQLite draft repository (`db` feature).
- `src/ui.rs`: Dioxus UI with Tailwind.
- `migrations/`, `packaging/` (Linux "Open with" entry).

## Features
Tabs, open/new/save, Ctrl/Cmd+S, line numbers, find and replace all, themes, 5 MB limit, background draft autosave every 3 s (desktop/Android) while the app is running, files opened from command-line arguments.

## Setup
Install Rust (rustup), then `cargo install dioxus-cli --version 0.7.10 --locked`.
Linux desktop also needs: `libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev libssl-dev`.
Windows needs WebView2; macOS needs Xcode command line tools.

## Run
    dx serve --platform desktop
    dx serve --platform web --no-default-features --features web
    dx serve --platform android --no-default-features --features mobile
Android needs Android Studio, SDK, NDK, `ANDROID_HOME`, `ANDROID_NDK_HOME` and `rustup target add aarch64-linux-android`.
`dx` generates `assets/tailwind.css` from `tailwind.css`; plain `cargo run` leaves the app unstyled unless `dx` has run.

## Test, build, deploy
    cargo test
    cargo clippy --all-targets
    dx bundle --release --platform desktop
    dx bundle --release --platform web --no-default-features --features web
    dx bundle --release --platform android --no-default-features --features mobile
Host the web output folder on any static HTTPS host. Sign Android releases with your own keystore.
Linux "Open with": put the binary on PATH and copy `packaging/fileeditor.desktop` to `~/.local/share/applications/`.

## Dependencies
`cargo add <crate>` adds, `cargo update` updates within the allowed versions, `cargo remove <crate>` removes. Commit `Cargo.lock`.

## Database and migrations
SQLite lives at `~/.fileeditor/drafts.db`. The migration runs at startup. IDs are UUIDs.
Only one idempotent migration exists; before changing the schema, add versioned migrations (`sea-orm-migration`).
PostgreSQL: add the `sqlx-postgres` feature to `sea-orm`, pass a `postgres://` URL to `Repo::open`, and copy rows across.

## Security and permissions
The OS still controls file access; no code technique bypasses that. Drafts, including `.env` contents, are stored unencrypted.

## Limits
- Android: not registered as an "Open with" target (needs an intent filter and native bridge), and download-style saving may not work in its WebView.
- macOS "Open with" sends an event, not arguments, so it is not handled.
- Web: drafts are not persisted. No syntax highlighting. No background service after the app closes.
