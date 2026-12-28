use super::{API, BTN, INPUT, TOKEN, call, toast};
use dioxus::prelude::*;
use gloo_net::http::{Method, RequestBuilder};
use serde_json::{Value, json};

async fn upload(method: Method, path: String, e: FormEvent) -> Result<String, String> {
    let file = e.files().into_iter().next().ok_or("No file")?;
    let bytes = file.read_bytes().await.map_err(|e| e.to_string())?;
    let body = gloo_net::http::Request::from(
        RequestBuilder::new(&format!("{API}/{path}"))
            .method(method)
            .header("Authorization", &format!("Bearer {}", TOKEN.peek()))
            .body(js_sys::Uint8Array::from(&bytes[..]))
            .map_err(|e| e.to_string())?,
    );
    let res = body.send().await.map_err(|e| e.to_string())?;
    let ok = res.ok();
    let text = res.text().await.unwrap_or_default();
    if ok { Ok(text) } else { Err(text) }
}
async fn download(name: String) -> Option<()> {
    let res = gloo_net::http::Request::get(&format!("{API}/export/{name}"))
        .header("Authorization", &format!("Bearer {}", TOKEN.peek()))
        .send()
        .await
        .ok()?;
    if !res.ok() {
        return None;
    }
    let bytes = res.binary().await.ok()?;
    let js = document::eval(
        "const [b, n] = await dioxus.recv(); const a = document.createElement('a'); a.href = URL.createObjectURL(new Blob([new Uint8Array(b)])); a.download = n; a.click(); URL.revokeObjectURL(a.href);",
    );
    js.send((bytes, format!("{name}.xlsx"))).ok()
}
#[component]
pub fn Files(resource: &'static str, onimport: EventHandler<()>) -> Element {
    rsx! { div { class: "mb-4 flex flex-wrap items-center gap-3",
        button { class: BTN, onclick: move |_| { spawn(async move { if download(resource.into()).await.is_none() { toast("Export failed"); } }); }, "Export Excel" }
        if resource == "patients" || resource == "services" {
            label { "Import Excel " input { r#type: "file", accept: ".xls,.xlsx", onchange: move |e| { spawn(async move {
                match upload(Method::POST, format!("import/{resource}"), e).await { Ok(m) => { toast(m); onimport.call(()); } Err(m) => toast(m) }
            }); } } }
        }
    } }
}
#[component]
pub fn Photo(id: String) -> Element {
    let path = use_signal(|| format!("patients/{id}/photo"));
    let mut photo = use_resource(move || async move { call(Method::GET, path(), None).await.ok() });
    let src = photo
        .read()
        .clone()
        .flatten()
        .and_then(|v| v["data"].as_str().map(String::from));
    rsx! { div { class: "my-2",
        if let Some(src) = src { img { class: "h-24 w-24 rounded object-cover", src, alt: "Patient photo" } }
        input { r#type: "file", accept: "image/png,image/jpeg", onchange: move |e| { spawn(async move {
            match upload(Method::PUT, path(), e).await { Ok(_) => photo.restart(), Err(m) => toast(m) }
        }); } }
    } }
}
#[component]
pub fn Account() -> Element {
    let mut f = use_signal(|| json!({ "role": "staff" }));
    let mut set = move |k: &str, v: String| f.write()[k] = Value::String(v);
    let mut users = use_resource(|| async { call(Method::GET, "users".into(), None).await.ok() });
    let list = users
        .read()
        .clone()
        .flatten()
        .and_then(|v| v.as_array().cloned());
    let send = move |m: Method, path: String| {
        spawn(async move {
            match call(m, path, Some(f().to_string())).await {
                Ok(_) => {
                    toast("Done");
                    users.restart();
                }
                Err(e) => toast(e),
            }
        });
    };
    rsx! { div { class: "max-w-md space-y-3",
        h1 { class: "text-2xl font-bold", "Account" }
        input { class: INPUT, r#type: "password", placeholder: "Current password", oninput: move |e| set("old", e.value()) }
        input { class: INPUT, r#type: "password", placeholder: "New password (12+)", oninput: move |e| set("new", e.value()) }
        button { class: BTN, onclick: move |_| send(Method::POST, "password".into()), "Change my password" }
        if let Some(list) = list {
            h2 { class: "pt-4 font-bold", "Users" }
            input { class: INPUT, placeholder: "Username", oninput: move |e| set("username", e.value()) }
            input { class: INPUT, r#type: "password", placeholder: "Password for new user", oninput: move |e| set("password", e.value()) }
            select { class: INPUT, onchange: move |e| set("role", e.value()), option { value: "staff", "Staff" } option { value: "admin", "Admin" } }
            button { class: BTN, onclick: move |_| send(Method::POST, "users".into()), "Add user" }
            for u in list {
                div { class: "flex gap-3 border-b py-2",
                    span { class: "grow", {u["username"].as_str().unwrap_or_default()} " (" {u["role"].as_str().unwrap_or_default()} ")" }
                    button { onclick: { let id = u["id"].as_str().unwrap_or_default().to_string(); move |_| send(Method::PUT, format!("users/{id}")) }, "Reset to new password" }
                    button { class: "text-red-600", onclick: { let id = u["id"].as_str().unwrap_or_default().to_string(); move |_| send(Method::DELETE, format!("users/{id}")) }, "Delete" }
                }
            }
        }
    } }
}
#[component]
pub fn Contact() -> Element {
    let doctors = use_resource(|| async { call(Method::GET, "doctors".into(), None).await.ok() });
    let list = doctors
        .read()
        .clone()
        .flatten()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    rsx! {
        h1 { class: "mb-4 text-2xl font-bold", "Contact" }
        p { "ABC Nursing Home" } p { "78, Bharat Nagar, Solapur - 413 001" } p { "Phone: 1234567, 1234567" }
        h2 { class: "mb-2 mt-6 text-xl font-bold", "Emergency contacts" }
        div { class: "grid gap-3 sm:grid-cols-2 xl:grid-cols-3",
            for d in list { div { class: "rounded-xl border border-slate-300 p-3",
                p { class: "font-bold", {d["name"].as_str().unwrap_or_default()} }
                p { class: "text-slate-500", {d["specialization"].as_str().unwrap_or_default()} }
                for (label, key) in [("Mobile", "mobile"), ("Emergency", "emergency_mobile")] {
                    if let Some(n) = d[key].as_str().filter(|n| !n.is_empty()) {
                        p { "{label}: " a { class: "text-teal-700 underline", href: "tel:{n}", "{n}" } }
                    }
                }
            } }
        }
    }
}
