//! Reusable components and the API client.
use dioxus::prelude::*;
use gloo_net::http::Request;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const INPUT: &str = "mt-1 w-full rounded-md border border-slate-300 bg-white p-2.5 focus:outline-2 focus:outline-blue-500";
pub const BTN: &str = "rounded-md bg-blue-600 px-4 py-2.5 font-semibold text-white hover:bg-blue-700 disabled:opacity-50";
pub type Spec = (&'static str, &'static str, String);
pub fn f(name: &'static str, label: &'static str, kind: &str) -> Spec { (name, label, kind.into()) }

#[derive(Clone, Copy)]
pub struct Ctx { pub toast: Signal<Option<(bool, String)>>, pub dash: Resource<Result<Value, String>> }

pub async fn call(url: &str, body: Option<Value>) -> Result<Value, String> {
    let res = match body {
        Some(b) => Request::post(url).json(&b).map_err(|e| e.to_string())?.send().await,
        None => Request::get(url).send().await,
    }.map_err(|_| "Cannot reach the server.".to_string())?;
    if !res.ok() { return Err(res.text().await.unwrap_or_default()); }
    Ok(display(res.json().await.unwrap_or_default()))
}
/// Rewrites every ISO date in a server response as DD-MM-YYYY.
pub fn show(s: &str) -> String {
    let iso = |w: &[u8]| w.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() });
    let (mut out, mut i) = (String::new(), 0);
    while i < s.len() {
        if s.as_bytes().get(i..i + 10).is_some_and(iso) {
            out += &format!("{}-{}-{}", &s[i + 8..i + 10], &s[i + 5..i + 7], &s[i..i + 4]);
            i += 10;
        } else if let Some(c) = s[i..].chars().next() { out.push(c); i += c.len_utf8(); }
    }
    out
}
fn display(v: Value) -> Value {
    match v {
        Value::String(s) => Value::String(show(&s)),
        Value::Array(a) => Value::Array(a.into_iter().map(display).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, display(v))).collect()),
        other => other,
    }
}
pub fn month_label(m: &str) -> String { m.split_once('-').map_or(m.to_string(), |(y, mo)| format!("{mo}-{y}")) }
/// Typed DD-MM-YYYY or MM-YYYY back to the API form.
fn to_iso(s: &str, kind: &str) -> Option<String> {
    let p: Vec<&str> = s.split('-').collect();
    let n = |x: &str, len: usize| x.len() == len && x.bytes().all(|c| c.is_ascii_digit());
    match (kind, p.as_slice()) {
        ("date", [d, m, y]) if n(d, 2) && n(m, 2) && n(y, 4) => Some(format!("{y}-{m}-{d}")),
        ("month", [m, y]) if n(m, 2) && n(y, 4) => Some(format!("{y}-{m}")),
        _ => None,
    }
}
fn dashes(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().filter(char::is_ascii_digit).take(8).enumerate() { if i == 2 || i == 4 { out.push('-'); } out.push(c); }
    out
}
pub fn send(ctx: Ctx, url: String, body: Value, done: &'static str) {
    let Ctx { mut toast, mut dash } = ctx;
    spawn(async move {
        match call(&url, Some(body)).await {
            Ok(_) => { toast.set(Some((true, done.into()))); dash.restart(); }
            Err(e) => { toast.set(Some((false, e))); dash.restart(); }
        }
    });
}
pub fn text(v: &Value) -> String { v.as_str().unwrap_or_default().to_string() }
pub fn list(v: &Value) -> Vec<Value> { v.as_array().cloned().unwrap_or_default() }
pub fn strings(v: &Value) -> Vec<String> { list(v).iter().map(text).collect() }
pub fn grid(v: &Value) -> Vec<Vec<String>> { list(v).iter().map(strings).collect() }

#[component]
pub fn Icon(path: String) -> Element {
    rsx! { svg { class: "h-5 w-5 shrink-0", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", stroke_linejoin: "round", path { d: "{path}" } } }
}
#[component]
pub fn Card(title: String, children: Element) -> Element {
    rsx! { section { class: "min-w-0 rounded-lg border-t-4 border-blue-600 bg-white p-4 shadow-sm space-y-3", h2 { class: "font-semibold", "{title}" } {children} } }
}
#[component]
pub fn Stat(value: String, label: String, color: String) -> Element {
    rsx! { div { class: "rounded-lg p-4 text-white shadow-sm {color}", p { class: "text-3xl font-bold", "{value}" } p { class: "text-sm capitalize", "{label}" } } }
}
#[component]
pub fn Tabs(names: Vec<String>, tab: Signal<usize>) -> Element {
    let mut tab = tab;
    rsx! { div { class: "flex flex-wrap gap-1 border-b border-slate-300",
        for (i, name) in names.into_iter().enumerate() {
            button { class: if tab() == i { "border-b-2 border-blue-600 px-4 py-2 font-semibold text-blue-700" } else { "px-4 py-2 text-slate-600" }, onclick: move |_| tab.set(i), "{name}" }
        }
    } }
}
fn tone(cell: &str) -> &'static str {
    match cell {
        "Present" | "approved" => "rounded-full bg-emerald-100 px-2 py-0.5 text-emerald-800",
        "Absent" | "rejected" | "unapproved" | "revoked" | "disabled" => "rounded-full bg-red-100 px-2 py-0.5 text-red-800",
        "Half day" | "pending" | "hold" | "revoke requested" | "returned" | "Missing check-out" => "rounded-full bg-amber-100 px-2 py-0.5 text-amber-800",
        "Leave" | "On duty" | "Unpaid leave" | "Holiday" | "Weekly off" | "Checked in" => "rounded-full bg-sky-100 px-2 py-0.5 text-sky-800",
        _ => "",
    }
}
#[component]
pub fn Table(head: Vec<String>, rows: Vec<Vec<String>>, pick: Option<EventHandler<Vec<String>>>) -> Element {
    let mut query = use_signal(String::new);
    let q = query().to_lowercase();
    let shown: Vec<_> = rows.into_iter().filter(|r| r.iter().any(|c| c.to_lowercase().contains(&q))).collect();
    rsx! {
        input { class: "{INPUT} max-w-xs", r#type: "search", placeholder: "Search", aria_label: "Search table", oninput: move |e| query.set(e.value()) }
        div { class: "max-h-[28rem] overflow-auto",
            table { class: "w-full text-left text-sm",
                thead { class: "sticky top-0 bg-slate-100", tr { for h in head { th { class: "whitespace-nowrap p-2", "{h}" } } if pick.is_some() { th {} } } }
                tbody { for row in shown.clone() { tr { class: "border-t hover:bg-slate-50",
                    for c in row.clone() { td { class: "whitespace-nowrap p-2", span { class: tone(&c), "{c}" } } }
                    if let Some(pick) = pick { td { button { class: "font-semibold text-blue-700", onclick: move |_| pick.call(row.clone()), "Open" } } }
                } } }
            }
        }
        if shown.is_empty() { p { class: "text-slate-500", "No records." } }
    }
}
type Data = Signal<BTreeMap<String, String>>;
#[component]
fn Input(form: Data, name: String, label: String, kind: String) -> Element {
    let mut form = form;
    let value = form.read().get(&name).cloned().unwrap_or_default();
    let (typed, picked) = (name.clone(), name.clone());
    let save = move |e: FormEvent| { form.write().insert(name.clone(), e.value()); };
    rsx! { label { class: "block text-sm font-medium", "{label}"
        if kind == "textarea" {
            textarea { class: INPUT, rows: 5, value, oninput: save }
            input { r#type: "file", accept: ".csv,text/csv", class: "mt-1 block text-sm", onchange: move |e: FormEvent| { let name = typed.clone(); async move {
                if let Some(file) = e.files().first() { if let Ok(content) = file.read_string().await { form.write().insert(name, content); } }
            } } }
        }
        else if kind == "date" {
            div { class: "flex gap-2",
                input { class: INPUT, placeholder: "DD-MM-YYYY", inputmode: "numeric", maxlength: "10", value: "{value}", oninput: move |e| { form.write().insert(typed.clone(), dashes(&e.value())); } }
                div { class: "relative mt-1 flex w-12 shrink-0 items-center justify-center rounded-md border border-slate-300 bg-white text-blue-700",
                    Icon { path: "M4 5h16v16H4zM4 10h16M8 3v4M16 3v4" }
                    input { r#type: "date", aria_label: "Open calendar", class: "absolute inset-0 h-full w-full cursor-pointer opacity-0", onclick: move |_| { document::eval("document.activeElement?.showPicker?.()"); }, onchange: move |e| { form.write().insert(picked.clone(), show(&e.value())); document::eval("document.activeElement.value = ''"); } }
                }
            }
        }
        else if kind == "month" { input { class: INPUT, placeholder: "MM-YYYY", maxlength: "7", value: "{value}", oninput: save } }
        else if let Some(options) = kind.strip_prefix("select:") {
            select { class: INPUT, value: "{value}", onchange: save,
                option { value: "", "Choose" }
                for o in options.split('|') { option { value: "{o}", selected: o == value, "{o}" } }
            }
        } else { input { class: INPUT, r#type: "{kind}", value: "{value}", oninput: save } }
    } }
}
#[component]
pub fn PostForm(title: String, url: String, fields: Vec<Spec>, preset: Option<String>) -> Element {
    let ctx = use_context::<Ctx>();
    let mut form: Data = use_signal(move || preset.map(|e| BTreeMap::from([("email".to_string(), e)])).unwrap_or_default());
    let mut busy = use_signal(|| false);
    let kinds: Vec<(&str, String)> = fields.iter().map(|f| (f.0, f.2.clone())).collect();
    rsx! { Card { title,
        form { class: "space-y-3", onsubmit: move |e| {
                e.prevent_default();
                let Ctx { mut toast, mut dash } = ctx;
                let mut data = form();
                for (name, kind) in &kinds {
                    if kind != "date" && kind != "month" { continue; }
                    if let Some(v) = data.get_mut(*name).filter(|v| !v.is_empty()) {
                        let Some(iso) = to_iso(v, kind) else { toast.set(Some((false, "Enter dates as DD-MM-YYYY, months as MM-YYYY.".into()))); return; };
                        *v = iso;
                    }
                }
                let (url, body) = (url.clone(), json!(data));
                busy.set(true);
                let quiet = url == "/api/login";
                spawn(async move {
                    match call(&url, Some(body)).await {
                        Ok(_) => { form.write().clear(); if !quiet { toast.set(Some((true, "Saved.".into()))); } dash.restart(); }
                        Err(e) => { toast.set(Some((false, e))); dash.restart(); }
                    }
                    busy.set(false);
                });
            },
            for (name, label, kind) in fields { Input { form, name, label, kind } }
            button { class: BTN, disabled: busy(), if busy() { "Please wait..." } else { "Submit" } }
        }
    } }
}
