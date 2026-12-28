pub mod core;
pub mod data;
#[cfg(target_os = "android")]
mod ui;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    blitz_shell::set_android_app(app);
    dioxus_native::launch(ui::App);
}
