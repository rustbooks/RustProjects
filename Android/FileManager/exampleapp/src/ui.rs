use crate::{core::*, data::{self, Entry}};
use dioxus_native::prelude::*;
use std::path::PathBuf;

const HOME: &str = "/storage/emulated/0";
const BTN: &str = "px-3 py-2 m-1 rounded-lg bg-slate-700 text-slate-100";

#[derive(Clone, Copy, PartialEq)]
enum Ask { Folder, File, Rename, Search }

#[component]
fn Btn(label: String, onpress: EventHandler<()>) -> Element {
    rsx! { button { class: BTN, onclick: move |_| onpress.call(()), "{label}" } }
}

#[component]
pub fn App() -> Element {
    let mut dir = use_signal(|| PathBuf::from(HOME));
    let mut tick = use_signal(|| 0u32);
    let mut sel = use_signal(|| None::<Entry>);
    let mut clip = use_signal(|| None::<(PathBuf, bool)>);
    let mut ask = use_signal(|| None::<Ask>);
    let mut text = use_signal(String::new);
    let mut query = use_signal(String::new);
    let mut hidden = use_signal(|| false);
    let mut sort = use_signal(|| 0u8);
    let mut confirm = use_signal(|| false);
    let mut upper = use_signal(|| false);
    let mut view = use_signal(|| None::<String>);
    let mut status = use_signal(String::new);

    let listing = use_memo(move || { tick(); data::list(&dir()).map_err(|e| e.to_string()) });
    let mut go = move |p: PathBuf| { dir.set(p); sel.set(None); view.set(None); query.set(String::new()); status.set(String::new()); };
    let mut done = move |r: std::io::Result<()>| {
        status.set(r.map_or_else(|e| e.to_string(), |_| "Done".into()));
        sel.set(None);
        tick += 1;
    };
    let mut prompt = move |a: Ask, initial: String| { text.set(initial); ask.set(Some(a)); };

    let (mut items, error) = match listing() { Ok(v) => (v, None), Err(e) => (vec![], Some(e)) };
    let q = query().to_lowercase();
    items.retain(|e| (hidden() || !e.name.starts_with('.')) && e.name.to_lowercase().contains(&q));
    items.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| match sort() {
        1 => b.size.cmp(&a.size),
        2 => b.modified.cmp(&a.modified),
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    }));
    let total = items.len();
    items.truncate(300);

    rsx! {
        style { {include_str!("../assets/style.css")} }
        div { class: "flex flex-col h-screen pt-8 bg-slate-900 text-slate-100 text-base xl:text-xl",
            div { class: "flex items-center px-3",
                svg { width: "28", height: "28", view_box: "0 0 24 24", path { d: "M3 5h6l2 2h10v12H3z", fill: "#14b8a6" } }
                span { class: "ml-2 font-bold", "exampleapp" }
            }
            div { class: "px-3 text-sm text-slate-400 break-all", "{dir().display()}" }
            if let Some(a) = ask() {
                div { class: "p-2",
                    div { class: "p-2 border border-teal-500 rounded-lg", "{text}_" }
                    div { class: "flex flex-wrap",
                        for c in "abcdefghijklmnopqrstuvwxyz0123456789._-() ".chars() {
                            Btn { label: if c == ' ' { "space".to_string() } else if upper() { c.to_ascii_uppercase().to_string() } else { c.to_string() },
                                onpress: move |_| text.write().push(if upper() { c.to_ascii_uppercase() } else { c }) }
                        }
                        Btn { label: "Shift", onpress: move |_| upper.toggle() }
                        Btn { label: "Delete letter", onpress: move |_| { text.write().pop(); } }
                        Btn { label: "Cancel", onpress: move |_| ask.set(None) }
                        Btn { label: "OK", onpress: move |_| {
                            let name = text();
                            if a == Ask::Search { query.set(name); ask.set(None); return; }
                            if !valid_name(&name) { status.set("Invalid name".into()); return; }
                            let to = dir().join(&name);
                            match (a, sel()) {
                                (Ask::Rename, Some(e)) => done(data::rename(&dir().join(e.name), &to)),
                                _ => done(data::create(&to, a == Ask::Folder)),
                            }
                            ask.set(None);
                        } }
                    }
                }
            } else {
                div { class: "flex flex-wrap px-2",
                    Btn { label: "Up", onpress: move |_| { if let Some(p) = dir().parent() { go(p.into()) } } }
                    Btn { label: "Home", onpress: move |_| go(HOME.into()) }
                    Btn { label: "Root", onpress: move |_| go("/".into()) }
                    Btn { label: "Drives", onpress: move |_| go("/storage".into()) }
                    Btn { label: "New folder", onpress: move |_| prompt(Ask::Folder, String::new()) }
                    Btn { label: "New file", onpress: move |_| prompt(Ask::File, String::new()) }
                    Btn { label: "Search", onpress: move |_| prompt(Ask::Search, query()) }
                    Btn { label: ["Sort: name", "Sort: size", "Sort: date"][sort() as usize], onpress: move |_| sort.set((sort() + 1) % 3) }
                    Btn { label: "Hidden", onpress: move |_| hidden.toggle() }
                    Btn { label: "Refresh", onpress: move |_| tick += 1 }
                    if let Some((from, cut)) = clip() {
                        Btn { label: "Paste", onpress: move |_| {
                            let Some(name) = from.file_name() else { return };
                            let to = dir().join(name);
                            let r = if cut { data::rename(&from, &to) } else { data::copy(&from, &to) };
                            if r.is_ok() && cut { clip.set(None); }
                            done(r);
                        } }
                    }
                }
            }
            if let Some(e) = sel() {
                div { class: "px-3 py-1 bg-slate-800",
                    div { class: "break-all", "{e.name}  {human_size(e.size)}  {permissions(e.mode)}" }
                    div { class: "flex flex-wrap",
                        Btn { label: "Copy", onpress: { let n = e.name.clone(); move |_| { clip.set(Some((dir().join(&n), false))); sel.set(None); } } }
                        Btn { label: "Cut", onpress: { let n = e.name.clone(); move |_| { clip.set(Some((dir().join(&n), true))); sel.set(None); } } }
                        Btn { label: "Rename", onpress: { let n = e.name.clone(); move |_| prompt(Ask::Rename, n.clone()) } }
                        Btn { label: if confirm() { "Confirm delete" } else { "Delete" }, onpress: { let n = e.name.clone(); move |_| {
                            if confirm() { done(data::delete(&dir().join(&n))); }
                            confirm.toggle();
                        } } }
                        Btn { label: "Close", onpress: move |_| { sel.set(None); view.set(None); } }
                    }
                }
            }
            div { class: "px-3 text-amber-300", "{status}" }
            if let Some(err) = error {
                div { class: "p-3", "Cannot open this folder: {err}. For shared storage, allow Settings > Apps > Special app access > All files access > exampleapp, then tap Refresh." }
            }
            div { class: "flex-1 overflow-auto px-2",
                if let Some(body) = view() {
                    pre { class: "p-2 text-sm whitespace-pre-wrap", "{body}" }
                } else {
                    for e in items {
                        div { key: "{e.name}", class: "flex items-center border-b border-slate-700",
                            div { class: "flex-1 py-3 break-all",
                                onclick: { let e = e.clone(); move |_| {
                                    let p = dir().join(&e.name);
                                    if p.is_dir() { go(p) } else {
                                        view.set(Some(data::preview(&p).unwrap_or_else(|x| x.to_string())));
                                        sel.set(Some(e.clone()));
                                        confirm.set(false);
                                    }
                                } },
                                if e.dir { "📁 " } else { "📄 " } "{e.name}"
                            }
                            Btn { label: "More", onpress: { let e = e.clone(); move |_| { sel.set(Some(e.clone())); confirm.set(false); } } }
                        }
                    }
                    if total > 300 { div { class: "p-2", "Showing 300 of {total}. Use Search to narrow." } }
                }
            }
        }
    }
}
