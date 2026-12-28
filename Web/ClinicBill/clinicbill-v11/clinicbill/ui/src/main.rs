use dioxus::prelude::*;
use dioxus::core::spawn_forever;
use gloo_net::http::{Method, RequestBuilder};
use serde_json::Value;
use shared::{RESOURCES, Resource};
mod billing;
mod extra;
use extra::{Account, Contact, Files, Photo};
use billing::{Bills, DateInput, Dashboard, Picker, encode, show_date};
use std::collections::HashMap;

const API: &str = match option_env!("API_URL") { Some(u) => u, None => "http://127.0.0.1:3000/api/v1" };
const INPUT: &str = "w-full rounded-lg border border-slate-300 p-2";
const BTN: &str = "rounded-lg bg-teal-600 px-4 py-2 text-white";

static TOKEN: GlobalSignal<String> = Signal::global(String::new);
static TOAST: GlobalSignal<String> = Signal::global(String::new);

fn main() { dioxus::launch(app) }

async fn call(method: Method, path: String, body: Option<String>) -> Result<Value, String> {
    let req = RequestBuilder::new(&format!("{API}/{path}")).method(method)
        .header("Authorization", &format!("Bearer {}", TOKEN.peek()))
        .header("Content-Type", "application/json");
    let res = match body { Some(b) => req.body(b).map_err(|e| e.to_string())?.send().await, None => req.send().await }.map_err(|e| e.to_string())?;
    if res.status() == 403 { return Err("Only an admin can do this".into()); }
    if res.status() == 401 && !TOKEN.peek().is_empty() { TOKEN.write().clear(); }
    if !res.ok() { return Err(res.text().await.unwrap_or_default()); }
    Ok(res.json().await.unwrap_or_default())
}
fn toast(m: impl Into<String>) {
    let m = m.into();
    *TOAST.write() = m;
    spawn_forever(async { gloo_timers::future::TimeoutFuture::new(2000).await; TOAST.write().clear(); });
}

fn app() -> Element {
    let mut page = use_signal(|| 0usize);
    let mut open = use_signal(|| false);
    let mut pw = use_signal(String::new);
    let mut user = use_signal(String::new);
    let side = if open() { "translate-x-0" } else { "-translate-x-full" };
    rsx! {
        document::Stylesheet { href: asset!("/assets/tailwind.css") }
        if !TOAST.read().is_empty() { div { role: "status", class: "fixed right-4 top-4 z-50 rounded-lg bg-slate-900 px-4 py-3 text-white", "{TOAST}" } }
        if TOKEN.read().is_empty() {
            form { class: "mx-auto mt-24 max-w-sm space-y-3 p-6",
                onsubmit: move |e| { e.prevent_default(); spawn(async move {
                    let body = serde_json::json!({ "username": user(), "password": pw() }).to_string();
                    match call(Method::POST, "login".into(), Some(body)).await {
                        Ok(v) => { *TOKEN.write() = v["token"].as_str().unwrap_or_default().into(); pw.set(String::new()); }
                        Err(e) => toast(e),
                    }
                }); },
                h1 { class: "text-2xl font-bold", "ClinicBill" }
                input { class: INPUT, placeholder: "Username", oninput: move |e| user.set(e.value()) }
                input { class: INPUT, r#type: "password", placeholder: "Password", value: "{pw}", oninput: move |e| pw.set(e.value()) }
                button { class: BTN, "Sign in" }
            }
        } else {
            button { class: "print:hidden fixed left-3 top-3 z-30 rounded bg-slate-200 px-3 py-1 lg:hidden", onclick: move |_| open.toggle(), "☰" }
            aside { class: "print:hidden fixed inset-y-0 left-0 z-20 w-64 space-y-1 bg-slate-900 p-4 pt-16 text-white transition lg:translate-x-0 lg:pt-4 {side}",
                button { class: "block w-full rounded px-3 py-2 text-left hover:bg-slate-700", onclick: move |_| { page.set(RESOURCES.len()); open.set(false); }, "Dashboard" }
                for (i, r) in RESOURCES.iter().enumerate() {
                    button { class: "block w-full rounded px-3 py-2 text-left hover:bg-slate-700", onclick: move |_| { page.set(i); open.set(false); }, "{r.title}" }
                }
                for (n, label) in ["Account", "Contact"].into_iter().enumerate() {
                    button { class: "block w-full rounded px-3 py-2 text-left hover:bg-slate-700", onclick: move |_| { page.set(RESOURCES.len() + 1 + n); open.set(false); }, "{label}" }
                }
                button { class: "mt-6 px-3 text-slate-300", onclick: move |_| { spawn(async { let _ = call(Method::POST, "logout".into(), None).await; TOKEN.write().clear(); }); }, "Sign out" }
            }
            main { class: "p-4 pt-16 lg:ml-64 lg:p-8",
                if page() == RESOURCES.len() { Dashboard {} }
                if page() == RESOURCES.len() + 1 { Account {} }
                if page() == RESOURCES.len() + 2 { Contact {} }
                for r in RESOURCES.iter().skip(page()).take(1) { if r.name == "bills" { Bills {} } else { Screen { key: "{r.name}", index: page() } } }
            }
        }
    }
}

#[component]
fn Screen(index: usize) -> Element {
    let r: &'static Resource = &RESOURCES[index];
    let mut form = use_signal(HashMap::<String, String>::new);
    let mut editing = use_signal(String::new);
    let mut q = use_signal(String::new);
    let mut rows = use_resource(move || async move {
        call(Method::GET, format!("{}?q={}", r.name, encode(&q())), None).await
    });
    let list = rows.read().as_ref().and_then(|x| x.as_ref().ok()).and_then(|v| v.as_array().cloned()).unwrap_or_default();
    rsx! {
        div {
        h1 { class: "mb-4 text-2xl font-bold", "{r.title}" }
        Files { resource: r.name, onimport: move |_| rows.restart() }
        form { class: "mb-4 grid gap-3 sm:grid-cols-2 xl:grid-cols-4",
            onsubmit: move |e| { e.prevent_default(); spawn(async move {
                let id = editing();
                let (m, path) = if id.is_empty() { (Method::POST, r.name.to_string()) } else { (Method::PUT, format!("{}/{id}", r.name)) };
                match call(m, path, serde_json::to_string(&form()).ok()).await {
                    Ok(_) => { form.write().clear(); editing.set(String::new()); rows.restart(); toast("Saved"); }
                    Err(e) => toast(e),
                }
            }); },
            for &f in r.fields {
                if f == "patient_id" { Picker { resource: "patients", label: "Selected patient", value: form().get(f).cloned().unwrap_or_default(), onpick: move |v| { form.write().insert(f.into(), v); } } } else {
                if f == "date" { DateInput { value: form().get(f).cloned().unwrap_or_default(), onchange: move |v| { form.write().insert(f.into(), v); } } } else {
                input { class: INPUT, placeholder: f.replace('_', " "), value: form().get(f).cloned().unwrap_or_default(), oninput: move |e| { form.write().insert(f.into(), e.value()); } }
                }
                }
            }
            button { class: BTN, if editing().is_empty() { "Add" } else { "Update" } }
        }
        input { class: "{INPUT} mb-4", placeholder: "Search", value: "{q}", oninput: move |e| q.set(e.value()) }
        div { class: "grid gap-3",
            for row in list {
                div { class: "rounded-xl border border-slate-200 p-3 break-all",
                    dl { class: "grid gap-x-4 sm:grid-cols-3",
                        for (k, v) in row.as_object().cloned().unwrap_or_default() {
                            div { dt { class: "text-xs text-slate-500", "{k}" } dd { {if k == "date" { show_date(v.as_str().unwrap_or_default()) } else { v.as_str().map(String::from).unwrap_or(v.to_string()) }} } }
                        }
                    }
                    if r.name == "patients" { Photo { id: row["id"].as_str().unwrap_or_default().to_string() } }
                    button { class: "mr-4 text-teal-700", onclick: { let row = row.clone(); move |_| {
                        editing.set(row["id"].as_str().unwrap_or_default().into());
                        form.set(r.fields.iter().map(|&f| (f.to_string(), row[f].as_str().map(String::from).unwrap_or(row[f].to_string()))).collect());
                    } }, "Edit" }
                    button { class: "text-red-600", onclick: move |_| { let id = row["id"].as_str().unwrap_or_default().to_string(); spawn(async move {
                        match call(Method::DELETE, format!("{}/{id}", r.name), None).await { Ok(_) => { rows.restart(); toast("Deleted"); } Err(e) => toast(e) }
                    }); }, "Delete" }
                }
            }
        }
        }
    }
}
