mod academic;
mod api;
mod pages;
mod widgets;
use dioxus::prelude::*;
use gloo_net::http::Request;
use shared::*;

async fn fetch_me() -> Option<UserInfo> {
    let r = Request::get(&api::url("/me")).send().await.ok()?;
    if r.ok() { r.json().await.ok() } else { None }
}

fn close_if_narrow(mut open: Signal<bool>) {
    spawn(async move {
        if let Ok(w) = document::eval("return window.innerWidth").join::<f64>().await { if w < 960.0 { open.set(false); } }
    });
}

const EXTRA: [(&str, &str); 8] = [("scholarship", "Scholarships"), ("attendance", "Attendance"), ("rollno", "Assign Roll Numbers"), ("promote", "Promote / Demote"), ("lc", "Leaving Certificates"), ("bonafide", "Bonafide Certificates"), ("idcards", "ID Cards"), ("reports", "Reports")];

const GROUPS: [(&str, &[&str]); 6] = [
    ("Students", &["primary"]), ("Staff", &["staff"]), ("Scholarship setup", &["scheme"]),
    ("School", &["school", "year", "division", "holiday", "lcmaxcount"]),
    ("Student masters", &["religion", "category", "caste", "subcaste", "mothertongue"]),
    ("Other masters", &["designation", "lcremark", "otherschool"]),
];

#[component]
fn App() -> Element {
    let mut user = use_signal(|| None::<UserInfo>);
    let mut name = use_signal(String::new);
    let mut pass = use_signal(String::new);
    let mut toast = use_signal(String::new);
    let mut open = use_signal(|| true);
    let mut page = use_signal(|| "dashboard");
    let mut version = use_signal(|| 0u32);
    use_future(move || async move { user.set(fetch_me().await) });
    use_future(move || async move {
        if let Ok(w) = document::eval("return window.innerWidth").join::<f64>().await { if w < 960.0 { open.set(false); } }
    });
    // Notifications close themselves after 4 seconds.
    use_effect(move || {
        if toast().is_empty() { return; }
        let n = *version.peek() + 1;
        version.set(n);
        spawn(async move {
            gloo_timers::future::TimeoutFuture::new(4000).await;
            if *version.peek() == n { toast.set(String::new()); }
        });
    });
    let submit = move |path: &'static str| {
        let c = Credentials { username: name(), password: pass() };
        spawn(async move {
            match api::post(path, &c).await {
                Ok(()) => {
                    pass.set(String::new());
                    if path == "/setup" { toast.set("✓ Administrator created. Now log in.".into()); }
                    user.set(fetch_me().await);
                }
                Err(e) => toast.set(e),
            }
        });
    };
    let mut dark = use_signal(|| false);
    use_future(move || async move {
        let js = "let t=null; try { t=localStorage.getItem('theme') } catch(e) {} return t ? t==='dark' : matchMedia('(prefers-color-scheme: dark)').matches";
        if let Ok(d) = document::eval(js).join::<bool>().await { dark.set(d); }
    });
    let toggle_theme = move |_| {
        dark.toggle();
        let t = if dark() { "dark" } else { "light" };
        document::eval(&format!("try {{ localStorage.setItem('theme','{t}') }} catch(e) {{}}"));
    };
    // School name and logo come from School Information.
    let brand = use_resource(move || { page(); user(); async { api::get("/brand").await.unwrap_or_default().into_iter().next().unwrap_or_default() } });
    let school_name = brand().and_then(|b| b.get("name").cloned()).filter(|n| !n.is_empty()).unwrap_or_else(|| "School Management".to_string());
    let has_logo = brand().and_then(|b| b.get("logo").cloned()).is_some_and(|l| l == "1");
    let mut closed = use_signal(Vec::<&'static str>::new);
    rsx! {
        style { {include_str!("style.css")} }
        div { class: if dark() { "dark [color-scheme:dark]" } else { "[color-scheme:light]" },
        div { class: "min-h-screen bg-slate-100 text-slate-800 dark:bg-slate-900 dark:text-slate-100",
            widgets::Toast { toast }
            if let Some(u) = user() {
                nav { class: if open() { "fixed inset-y-0 left-0 z-30 w-64 overflow-y-auto bg-slate-800 p-2 transition-transform" } else { "fixed inset-y-0 left-0 z-30 w-64 -translate-x-full overflow-y-auto bg-slate-800 p-2 transition-transform" },
                    div { class: "mb-2 flex items-center justify-between border-b border-slate-600 px-2 py-2 font-bold text-white",
                        if has_logo { img { class: "mr-2 h-8 w-8 rounded bg-white object-contain", alt: "", src: api::url("/logo") } }
                        span { class: "flex-1", "{school_name}" }
                        button { class: "rounded px-2 hover:bg-white/10", "aria-label": "Close sidebar", onclick: move |_| open.set(false), "✕" }
                    }
                    button { class: if page() == "dashboard" { "nav nav-on" } else { "nav" }, onclick: move |_| { page.set("dashboard"); close_if_narrow(open) }, "🏠 Dashboard" }
                    for (group, keys) in GROUPS {
                        button { key: "{group}", class: "nav mt-2 justify-between font-semibold", "aria-expanded": !closed().contains(&group),
                            onclick: move |_| { let mut c = closed.write(); if let Some(i) = c.iter().position(|g| *g == group) { c.remove(i); } else { c.push(group); } },
                            span { "{group}" } span { if closed().contains(&group) { "▸" } else { "▾" } }
                        }
                        if !closed().contains(&group) {
                            div { class: "ml-3 border-l border-slate-600 pl-2",
                                for m in keys.iter().filter_map(|k| master(k)) {
                                    button { key: "{m.key}", class: if page() == m.key { "nav nav-on" } else { "nav" }, onclick: move |_| { page.set(m.key); close_if_narrow(open) }, "{m.title}" }
                                }
                            }
                        }
                    }
                    div { class: "mt-2 px-3 py-2 text-sm font-semibold text-slate-300", "Academics" }
                    for (k, title) in EXTRA {
                        button { key: "{k}", class: if page() == k { "nav nav-on" } else { "nav" }, onclick: move |_| { page.set(k); close_if_narrow(open) }, "{title}" }
                    }
                    if u.role == Role::Admin {
                        button { class: if page() == "activity" { "nav nav-on" } else { "nav" }, onclick: move |_| { page.set("activity"); close_if_narrow(open) }, "🕘 Activity Log" }
                    }
                    button { class: if page() == "account" { "nav nav-on mt-2" } else { "nav mt-2" }, onclick: move |_| { page.set("account"); close_if_narrow(open) }, "👤 Users and password" }
                }
                if open() { div { class: "fixed inset-0 z-20 bg-black/50 lg:hidden", onclick: move |_| open.set(false) } }
                div { class: if open() { "transition-all lg:ml-64" } else { "transition-all" },
                    header { class: "sticky top-0 z-10 flex items-center gap-3 border-b border-slate-200 bg-white px-4 py-2 dark:border-slate-700 dark:bg-slate-800",
                        button { class: "btn", "aria-label": "Toggle sidebar", onclick: move |_| open.toggle(), "☰" }
                        strong { class: "hidden sm:block", "{school_name}" }
                        span { class: "ml-auto text-sm text-slate-500 dark:text-slate-400", "{u.username} ({u.role.as_str()})" }
                        button { class: "btn", "aria-label": "Toggle light or dark theme", onclick: toggle_theme, if dark() { "☀ Light" } else { "🌙 Dark" } }
                        button { class: "btn", onclick: move |_| async move {
                            if Request::post(&api::url("/logout")).send().await.is_ok() { user.set(None); page.set("dashboard"); }
                        }, "Log out" }
                    }
                    main { class: "mx-auto max-w-7xl p-3 sm:p-5",
                        h1 { class: "mb-4 text-2xl font-bold",
                            if let Some(m) = master(page()) { "{m.title}" } else if page() == "activity" { "Activity Log" } else if let Some((_, t)) = EXTRA.iter().find(|e| e.0 == page()) { "{t}" } else if page() == "account" { "Users and password" } else { "Dashboard" }
                        }
                        if let Some(m) = master(page()) {
                            for k in [*m] { pages::MasterPage { key: "{k.key}", kind: k, role: u.role, toast } }
                        } else if page() == "promote" {
                            academic::PromotePage { role: u.role, toast }
                        } else if page() == "lc" {
                            academic::LcPage { role: u.role, toast }
                        } else if page() == "scholarship" {
                            academic::ScholarshipPage { role: u.role, toast }
                        } else if page() == "attendance" {
                            academic::AttendancePage { toast }
                        } else if page() == "rollno" {
                            academic::RollNoPage { role: u.role, toast }
                        } else if page() == "bonafide" {
                            academic::BonafidePage { role: u.role, toast }
                        } else if page() == "idcards" {
                            academic::IdCardPage {}
                        } else if page() == "reports" {
                            academic::ReportPage {}
                        } else if page() == "activity" {
                            academic::ActivityPage {}
                        } else if page() == "account" {
                            pages::AccountPage { role: u.role, me: u.username.clone(), toast }
                        } else {
                            pages::Dashboard { page }
                        }
                    }
                }
            } else {
                div { class: "grid min-h-screen place-items-center p-4",
                    div { class: "card w-full max-w-sm",
                        div { class: "text-right", button { class: "btn btn-sm", onclick: toggle_theme, if dark() { "☀ Light" } else { "🌙 Dark" } } }
                        if has_logo { img { class: "mx-auto mb-2 h-20 object-contain", alt: "School logo", src: api::url("/logo") } }
                        h2 { class: "mb-4 text-center text-xl font-bold", "{school_name}" }
                        label { class: "label mb-3", "Username" input { class: "input", value: "{name}", oninput: move |e| name.set(e.value()) } }
                        label { class: "label mb-4", "Password" input { class: "input", r#type: "password", value: "{pass}", oninput: move |e| pass.set(e.value()) } }
                        button { class: "btn btn-primary w-full", onclick: move |_| submit("/login"), "Sign in" }
                        button { class: "btn mt-2 w-full", onclick: move |_| submit("/setup"), "First-time setup" }
                    }
                }
            }
        }
        }
    }
}

fn main() { dioxus::launch(App); }
