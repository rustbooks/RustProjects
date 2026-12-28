mod alerts;
mod alerts_page;
mod config;
mod form;
mod gradient;
mod validate;
mod layout;
mod showcase;
mod pages;
mod ui;
use dioxus::prelude::*;
use config::Shell;
use alerts_page::Alerts;
use pages::*;
use showcase::*;

#[derive(Routable, Clone, PartialEq)]
pub enum Route {
    #[layout(Shell)]
    #[route("/")]
    Dashboard {},
    #[route("/tables")]
    Tables {},
    #[route("/forms")]
    Forms {},
    #[route("/elements")]
    Elements {},
    #[route("/alerts")]
    Alerts {},
    #[end_layout]
    #[route("/login")]
    Login {},
    #[route("/:..path")]
    NotFound { path: Vec<String> },
}

/// Dark mode flag, shared by every page.
#[derive(Clone, Copy)]
pub struct Dark(pub Signal<bool>);

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let dark = use_context_provider(|| Dark(Signal::new(false))).0;
    rsx! {
        document::Meta { name: "viewport", content: "width=device-width, initial-scale=1" }
        document::Stylesheet { href: "https://fonts.googleapis.com/css2?family=Plus+Jakarta+Sans:wght@400;500;600;700&display=swap" }
        document::Stylesheet { href: asset!("/assets/tailwind.css") }
        div { class: if dark() { "dark" },
            div { class: "min-h-screen bg-slate-50 text-slate-800 dark:bg-slate-900 dark:text-slate-100",
                alerts::ToastProvider { Router::<Route> {} }
            }
        }
    }
}
