# exampleapp
Text and code editor for Android (Rust, Dioxus 0.7.10, Tailwind).

## Setup
1. Install rustup, Android Studio, and in SDK Manager: SDK Platform, Build-Tools, Platform-Tools, NDK, Command-line Tools. Use JDK 17 or Android Studio's bundled JBR.
2. Set `ANDROID_HOME` (SDK folder), `ANDROID_NDK_HOME` (SDK/ndk/<version>) and `JAVA_HOME`.
3. `cargo install dioxus-cli --version 0.7.12 --locked`
4. Enable USB debugging on the phone, tablet or TV; check with `adb devices`.
5. adb devices
6. adb shell getprop ro.product.model
7. adb shell getprop ro.build.version.release
8. adb shell getprop ro.product.cpu.abi
9. dx serve --platform android --target aarch64-linux-android
10. make apk/aab  : dx build --platform android --release --target aarch64-linux-android

## Run and test
    rustc --test --edition 2021 src/domain.rs -o t && ./t   # domain tests only
    dx serve --platform android         # debug on device
    dx build --platform android --release --target aarch64-linux-android
    dx build --platform android --target aarch64-linux-android
Tailwind is built automatically by dx. Commit the generated Cargo.lock.
Release APKs/AABs must be signed with your own key (apksigner, or Dioxus.toml [bundle.android]).

## Layout
`src/domain.rs` logic, `src/data.rs` storage bridge, `src/main.rs` UI, `android/` intents and file access.

## Behaviour
- Open from WhatsApp or a file manager with "Open with" or Share. Read-only files: use Save as.
- Autosave runs every 1.5 s; unsaved drafts are kept. UTF-8 files up to 1 MB.
- No database: settings and drafts use SharedPreferences, so SeaORM is not needed.
- Bit operations don't affect Android permissions. Access comes from the system file picker and intents.
