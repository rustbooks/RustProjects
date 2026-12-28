mod pages;
mod ui;

use dioxus::prelude::*;
use pages::*;
use serde_json::json;
use ui::*;

/// (page, icon path, lowest role: 0 everyone, 1 approver, 2 admin)
const MENU: [(&str, &str, u8); 9] = [
    ("Dashboard", "M3 11l9-8 9 8v10h-6v-6H9v6H3z", 0),
    ("My attendance", "M12 7v5l3 2M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0z", 0),
    ("Leave", "M4 5h16v16H4zM4 10h16M8 3v4M16 3v4", 0),
    ("Approvals", "M4 12l5 5L20 6", 1),
    ("Team report", "M5 20V10M12 20V4M19 20v-7", 1),
    ("Employees", "M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM2 21a7 7 0 0 1 14 0M17 4a4 4 0 0 1 0 7M18 14a7 7 0 0 1 4 7", 2),
    ("Settings", "M4 6h16M4 12h16M4 18h16M8 4v4M16 10v4M10 16v4", 2),
    ("Audit log", "M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01", 3),
    ("My profile", "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0", 0),
];

fn slug(name: &str) -> String { name.to_lowercase().replace(' ', "-") }
fn main() { dioxus::launch(App); }

#[component]
fn App() -> Element {
    let mut toast = use_signal(|| None::<(bool, String)>);
    let dash = use_resource(|| call("/api/dashboard", None));
    let ctx = use_context_provider(|| Ctx { toast, dash });
    let mut page = use_signal(String::new);
    // The address after "#" is the page, so Back, Forward, refresh and bookmarks work.
    use_future(move || async move {
        let mut js = document::eval("const f = () => dioxus.send(location.hash.slice(1)); addEventListener('hashchange', f); f(); await new Promise(() => {});");
        while let Ok(hash) = js.recv::<String>().await { page.set(hash); }
    });
    let mut drawer = use_signal(|| false);
    let mut mini = use_signal(|| false);
    // Close messages automatically; a newer message restarts the timer.
    use_resource(move || async move {
        if let Some((good, _)) = toast() {
            gloo_timers::future::TimeoutFuture::new(if good { 2000 } else { 5000 }).await;
            toast.set(None);
        }
    });
    let view = dash.read().clone();
    rsx! {
        document::Stylesheet { href: asset!("/assets/tailwind.css") }
        div { class: "min-h-screen bg-slate-100 text-slate-900", onkeydown: move |e| if e.key() == Key::Escape { drawer.set(false) },
            if let Some((good, message)) = toast() {
                button { role: "status", class: if good { "fixed right-3 top-16 z-50 max-w-sm rounded-md bg-emerald-700 p-3 text-left text-white shadow-lg" } else { "fixed right-3 top-16 z-50 max-w-sm rounded-md bg-red-700 p-3 text-left text-white shadow-lg" },
                    onclick: move |_| toast.set(None), "{message}  ✕" }
            }
            match view {
                None => rsx! { p { class: "p-8 text-center", "Loading..." } },
                Some(Err(_)) => rsx! { div { class: "mx-auto max-w-sm px-4 pt-16 space-y-4",
                    h1 { class: "text-center text-xl font-bold", "University attendance and leave" }
                    PostForm { title: "Sign in", url: "/api/login", fields: vec![f("email", "Email", "email"), f("password", "Password", "password"), f("code", "Two-step code (only if turned on)", "text")] }
                } },
                Some(Ok(d)) if d["must_change"] == true => rsx! { div { class: "mx-auto max-w-sm px-4 pt-16 space-y-4",
                    PostForm { title: "Change your password", url: "/api/password", fields: vec![f("current", "Current password", "password"), f("new", "New password (12+ characters)", "password")] }
                    button { class: "text-sm font-semibold text-blue-700", onclick: move |_| send(ctx, "/api/logout".into(), json!({}), "Signed out."), "Sign out" }
                } },
                Some(Ok(d)) => {
                    let role = text(&d["role"]);
                    let level = match role.as_str() { "admin" => 3, "hr" => 2, "hod" | "dean" => 1, _ => 0 };
                    let current = MENU.iter().find(|m| slug(m.0) == page() && m.2 <= level).map_or("Dashboard", |m| m.0);
                    let waiting = approvals(&d).len();
                    let hide = if mini() { "lg:hidden" } else { "" };
                    rsx! {
                        if drawer() { div { class: "fixed inset-0 z-30 bg-black/50 lg:hidden", onclick: move |_| drawer.set(false) } }
                        aside { class: "fixed inset-y-0 left-0 z-40 flex flex-col overflow-y-auto bg-slate-800 text-slate-200 transition-all duration-200 lg:visible lg:translate-x-0",
                            class: if drawer() { "visible translate-x-0" } else { "invisible -translate-x-full" },
                            class: if mini() { "w-64 lg:w-16" } else { "w-64" },
                            div { class: "border-b border-slate-700 p-4 font-bold {hide}", "University HR" }
                            div { class: "border-b border-slate-700 p-4 {hide}", p { {text(&d["name"])} } p { class: "text-xs capitalize text-slate-400", "{role}" } }
                            nav { class: "space-y-1 p-2", aria_label: "Main menu",
                                for (name, icon, _) in MENU.into_iter().filter(|m| m.2 <= level) {
                                    button { title: name, aria_current: if current == name { "page" } else { "false" },
                                        class: if current == name { "flex w-full items-center gap-3 rounded-md bg-blue-600 px-3 py-2.5 text-white" } else { "flex w-full items-center gap-3 rounded-md px-3 py-2.5 hover:bg-slate-700" },
                                        onclick: move |_| { document::eval(&format!("location.hash = '{}'", slug(name))); drawer.set(false); toast.set(None); },
                                        Icon { path: icon }
                                        span { class: "flex-1 text-left {hide}", "{name}" }
                                        if name == "Approvals" && waiting > 0 { span { class: "rounded-full bg-amber-400 px-2 text-xs font-bold text-slate-900 {hide}", "{waiting}" } }
                                    }
                                }
                            }
                        }
                        div { class: if mini() { "lg:pl-16" } else { "lg:pl-64" },
                            header { class: "sticky top-0 z-20 flex items-center gap-3 border-b bg-white px-4 py-3",
                                button { class: "lg:hidden", aria_label: "Open menu", onclick: move |_| drawer.set(true), Icon { path: "M4 6h16M4 12h16M4 18h16" } }
                                button { class: "hidden lg:block", aria_label: "Collapse menu", onclick: move |_| mini.toggle(), Icon { path: "M4 6h16M4 12h16M4 18h16" } }
                                h1 { class: "flex-1 text-lg font-semibold", "{current}" }
                                button { class: "text-sm font-semibold text-blue-700", onclick: move |_| { document::eval("location.hash = ''"); send(ctx, "/api/logout".into(), json!({}), "Signed out."); }, "Sign out" }
                            }
                            main { class: "space-y-4 p-4", key: "{current}",
                                match current {
                                    "My attendance" => rsx! { Attendance { d: d.clone() } },
                                    "Leave" => rsx! { Leave { d: d.clone() } },
                                    "Approvals" => rsx! { Approvals { d: d.clone() } },
                                    "Team report" => rsx! { Team { d: d.clone() } },
                                    "Employees" => rsx! { Employees { d: d.clone() } },
                                    "Settings" => rsx! { Settings { d: d.clone() } },
                                    "Audit log" => rsx! { Audit { d: d.clone() } },
                                    "My profile" => rsx! { Profile { d: d.clone() } },
                                    _ => rsx! { Dashboard { d: d.clone() } },
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
