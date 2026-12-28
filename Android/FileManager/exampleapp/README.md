# exampleapp: Android file manager (Rust, Dioxus 0.7.12 Blitz native)

## Status
Experimental. Not yet run on a device.

## Setup
1. Install Rust: https://rustup.rs
2. Install Android Studio; in SDK Manager add SDK Platform 34, Build-Tools, Platform-Tools and NDK.
3. Set `ANDROID_HOME` to the SDK folder and `ANDROID_NDK_ROOT` to the NDK version folder.
4. `rustup target add aarch64-linux-android armv7-linux-androideabi`
5. `cargo install cargo-apk`  (deprecated upstream, still the simplest NativeActivity packager)

## Run
Enable USB debugging, connect the device (`adb devices`), then:

    cargo apk run --lib
    adb shell appops set --uid com.example.exampleapp MANAGE_EXTERNAL_STORAGE allow

The second command grants "All files access" (or enable it in Settings), then tap Refresh.
Logs: `adb logcat`. Emulator (x86_64): `rustup target add x86_64-linux-android`, then add `--target x86_64-linux-android`.

## Release
Add `[package.metadata.android.signing.release]` with `path` and `keystore_password` for your keystore (do not commit it), then `cargo apk build --release --lib`.

## Test and maintain
`cargo test` (Linux or macOS; runs logic and file-operation tests).
`npx tailwindcss@3 -i tailwind.css -o assets/style.css --minify` after changing classes.
`cargo add`, `cargo update`, `cargo remove` manage dependencies.

## Structure
`src/core.rs` rules, `src/data.rs` file system, `src/ui.rs` UI, `vendor/blitz-shell` patched for touch (search `PATCH`).

## Features and limits
Browse, search, sort, hidden files, create, rename, copy, cut, paste, delete with confirm, 16 KB text preview, size and permissions.
No database: nothing needs storing. No root: protected system files and other apps' data stay inaccessible.
Not included: open files in other apps, multi-select, TV remote navigation, system keyboard (names use the built-in ASCII keypad).
Large copies run on the UI thread and freeze the screen until done.
