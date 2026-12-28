use dioxus::prelude::*;
use fileeditor::{core::*, model::Doc};

const BTN: &str = "px-3 py-1.5 rounded-md border border-slate-500/40 hover:bg-teal-600 hover:text-white focus-visible:outline-2 focus-visible:outline-teal-400 cursor-pointer";
const FIELD: &str = "px-2 py-1.5 rounded-md border border-slate-500/40 bg-transparent min-w-0";

/// Files passed by the OS ("Open with") or on the command line.
fn startup_docs() -> Vec<Doc> {
    if cfg!(target_arch = "wasm32") { return vec![]; }
    std::env::args().skip(1).filter_map(|p| {
        let meta = std::fs::metadata(&p).ok()?;
        if !meta.is_file() || meta.len() > MAX_BYTES as u64 { return None; }
        let text = std::fs::read_to_string(&p).ok()?;
        let name = p.rsplit(['/', '\\']).next().unwrap_or(&p).to_string();
        Some(Doc::new(name, Some(p), text))
    }).collect()
}

#[component]
pub fn App() -> Element {
    let mut docs = use_signal(startup_docs);
    let mut active = use_signal(|| 0usize);
    let mut dark = use_signal(|| true);
    let mut find = use_signal(String::new);
    let mut replace = use_signal(String::new);
    let mut status = use_signal(String::new);

    #[cfg(feature = "db")]
    let repo = use_resource(move || async move {
        use fileeditor::data::{default_url, Repo};
        let repo = match Repo::open(&default_url()).await {
            Ok(r) => r,
            Err(e) => { status.set(format!("Autosave is off: {e}")); return None; }
        };
        match repo.all().await {
            Ok(saved) => {
                let mut list = docs.write();
                for d in saved {
                    if !list.iter().any(|o| d.path.is_some() && o.path == d.path) { list.push(d); }
                }
            }
            Err(e) => status.set(format!("Could not restore drafts: {e}")),
        }
        Some(repo)
    });

    // Background autosave of drafts.
    #[cfg(feature = "db")]
    use_future(move || async move {
        let mut last: Vec<Doc> = vec![];
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            let Some(Some(r)) = repo.peek().clone() else { continue };
            let now = docs.peek().clone();
            let mut ok = true;
            for d in now.iter().filter(|d| !last.contains(d)) {
                ok &= r.save(d).await.is_ok();
            }
            for d in last.iter().filter(|d| !now.iter().any(|n| n.id == d.id)) {
                ok &= r.delete(d.id).await.is_ok();
            }
            if ok { last = now; } else { status.set("Autosave failed. Save your files.".into()); }
        }
    });

    let i = active().min(docs.read().len().saturating_sub(1));
    let doc = docs.read().get(i).cloned();

    let mut save = move || {
        let Some(d) = docs.peek().get(i).cloned() else { return };
        if cfg!(any(target_arch = "wasm32", target_os = "android")) {
            let js = document::eval("const [n,c]=await dioxus.recv();const a=document.createElement('a');a.href=URL.createObjectURL(new Blob([c]));a.download=n;a.click();URL.revokeObjectURL(a.href);");
            let _ = js.send((d.name.clone(), d.content.clone()));
            status.set(format!("Download started for {}", d.name));
        } else {
            let path = d.path.clone().unwrap_or_else(|| d.name.clone());
            match std::fs::write(&path, &d.content) {
                Ok(()) => { docs.write()[i].dirty = false; status.set(format!("Saved {path}")); }
                Err(e) => status.set(format!("Could not save {path}: {e}")),
            }
        }
    };

    let theme = if dark() { "bg-slate-900 text-slate-100" } else { "bg-slate-50 text-slate-900" };

    rsx! {
        document::Stylesheet { href: asset!("/assets/tailwind.css") }
        document::Meta { name: "viewport", content: "width=device-width, initial-scale=1" }
        main {
            class: "h-dvh flex flex-col text-sm md:text-base 2xl:text-xl {theme}",
            onkeydown: move |e| {
                if (e.modifiers().ctrl() || e.modifiers().meta()) && e.key().to_string().eq_ignore_ascii_case("s") {
                    e.prevent_default();
                    save();
                }
            },
            header { class: "flex flex-wrap gap-2 p-2 items-center",
                button { class: BTN, onclick: move |_| {
                    docs.write().push(Doc::new("untitled.txt".into(), None, String::new()));
                    active.set(docs.peek().len() - 1);
                }, "New" }
                label { class: BTN, "Open"
                    input { r#type: "file", class: "hidden", multiple: true, accept: EXTENSIONS,
                        onchange: move |e: FormEvent| {
                            for f in e.files() {
                                spawn(async move {
                                    let name = f.name();
                                    if f.size() > MAX_BYTES as u64 { status.set(format!("{name} is over 5 MB")); return; }
                                    match f.read_string().await {
                                        Ok(text) => {
                                            let p = f.path().to_string_lossy().into_owned();
                                            let path = (p.contains(['/', '\\'])).then_some(p);
                                            docs.write().push(Doc::new(name, path, text));
                                            active.set(docs.peek().len() - 1);
                                        }
                                        Err(err) => status.set(format!("{name} is not readable text: {err}")),
                                    }
                                });
                            }
                        }
                    }
                }
                button { class: BTN, onclick: move |_| save(), "Save" }
                button { class: BTN, onclick: move |_| dark.toggle(), "Theme" }
                input { class: FIELD, placeholder: "Find", value: "{find}", oninput: move |e| find.set(e.value()) }
                input { class: FIELD, placeholder: "Replace with", value: "{replace}", oninput: move |e| replace.set(e.value()) }
                button { class: BTN, onclick: move |_| {
                    let needle = find();
                    if needle.is_empty() || docs.peek().is_empty() { return; }
                    let n = docs.peek()[i].content.matches(&needle).count();
                    if n > 0 {
                        let d = &mut docs.write()[i];
                        d.content = d.content.replace(&needle, &replace());
                        d.dirty = true;
                    }
                    status.set(format!("Replaced {n}"));
                }, "Replace all" }
            }
            nav { class: "flex overflow-x-auto gap-1 px-2 shrink-0",
                for (n, d) in docs.read().iter().enumerate() {
                    div { key: "{d.id}", class: if n == i { "flex border-b-2 border-teal-400" } else { "flex opacity-60" },
                        button { class: "px-2 py-1 whitespace-nowrap", onclick: move |_| active.set(n), "{d.name}" if d.dirty { " •" } }
                        button { class: "px-1", aria_label: "Close {d.name}", onclick: move |_| {
                            if docs.peek()[n].dirty { status.set("Save this file before closing it".into()); return; }
                            docs.write().remove(n);
                        }, "×" }
                    }
                }
            }
            if let Some(d) = doc {
                input { class: "mx-2 my-1 {FIELD}", aria_label: "File name or path",
                    value: d.path.clone().unwrap_or(d.name.clone()),
                    oninput: move |e| {
                        let v = e.value();
                        let d = &mut docs.write()[i];
                        d.name = v.rsplit(['/', '\\']).next().unwrap_or("").to_string();
                        d.path = v.contains(['/', '\\']).then_some(v);
                        d.dirty = true;
                    }
                }
                div { class: "flex-1 overflow-auto flex items-start font-mono leading-6",
                    pre { class: "px-3 py-2 text-right opacity-50 select-none sticky left-0 {theme}", "{line_numbers(line_count(&d.content))}" }
                    textarea {
                        key: "{d.id}", class: "flex-1 py-2 pr-4 bg-transparent resize-none outline-none overflow-y-hidden leading-6 whitespace-pre",
                        wrap: "off", spellcheck: "false", rows: "{line_count(&d.content) + 1}",
                        value: "{d.content}",
                        oninput: move |e| { let d = &mut docs.write()[i]; d.content = e.value(); d.dirty = true; }
                    }
                }
                footer { class: "flex flex-wrap gap-4 px-3 py-1 border-t border-slate-500/30",
                    span { "{language(&d.name)}" }
                    span { "{line_count(&d.content)} lines" }
                    span { "{char_count(&d.content)} characters" }
                    span { role: "status", "{status}" }
                }
            } else {
                div { class: "flex-1 grid place-content-center p-6 text-center", p { "Open a file or create a new one." } p { "{status}" } }
            }
        }
    }
}
