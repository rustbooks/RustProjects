//! UI layer.
mod data;
mod domain;
use dioxus::prelude::*;
use domain::Buffer;
fn main() { dioxus::launch(App); }

#[component]
fn Btn(#[props(into)] label: String, onclick: EventHandler<()>) -> Element {
    rsx! { button { class: "min-h-11 px-3 rounded-md text-sm font-medium hover:bg-teal-600/20 focus-visible:outline-2 focus-visible:outline-teal-500", onclick: move |_| onclick.call(()), "{label}" } }
}

#[component]
fn App() -> Element {
    let mut buf = use_signal(Buffer::default);
    let mut file = use_signal(|| (String::new(), "untitled.txt".to_string()));
    let mut dirty = use_signal(|| false);
    let mut auto = use_signal(|| true);
    let mut dark = use_signal(|| true);
    let mut status = use_signal(|| "Ready".to_string());
    let mut find = use_signal(String::new);
    let mut repl = use_signal(String::new);

    let save = move || async move {
        let (uri, name) = file();
        let text = buf.peek().text.clone();
        if uri.is_empty() { data::save_as(name, text); return; }
        if data::save(uri.clone(), text.clone()).await {
            if buf.peek().text == text && file.peek().0 == uri { dirty.set(false); data::put(format!("d:{uri}"), String::new()); }
            status.set("Saved".into());
        } else { status.set("Can't write here. Use Save as.".into()); }
    };
    let stash = move || if *dirty.peek() { data::put(format!("d:{}", file.peek().0), buf.peek().text.clone()); };

    use_future(move || async move {
        dark.set(data::get("light".into()).await.is_empty());
        auto.set(data::get("manual".into()).await.is_empty());
        let draft = data::get("d:".into()).await;
        if !draft.is_empty() { buf.set(Buffer::new(draft)); dirty.set(true); }
        let mut events = document::eval(data::POLL);
        while let Ok(msg) = events.recv::<Option<data::Incoming>>().await {
            match msg {
                Some((uri, name, _)) if uri == "!" => status.set(name),
                Some((uri, name, text)) => {
                    if file.peek().0.is_empty() && buf.peek().text == text { data::put("d:".into(), String::new()); } else { stash(); }
                    let draft = data::get(format!("d:{uri}")).await;
                    let restored = !draft.is_empty() && draft != text;
                    status.set(if restored { "Unsaved draft restored".into() } else { "Opened".into() });
                    dirty.set(restored);
                    buf.set(Buffer::new(if restored { draft } else { text }));
                    file.set((uri, name));
                }
                None if *dirty.peek() => {
                    stash();
                    if *auto.peek() && !file.peek().0.is_empty() { save().await; }
                }
                None => {}
            }
        }
    });

    let text = buf.read().text.clone();
    let (lines, width) = domain::metrics(&text);
    let numbers = (1..=lines).map(|n| n.to_string()).collect::<Vec<_>>().join("\n");
    let hits = if find.read().is_empty() { 0 } else { text.matches(find.read().as_str()).count() };
    let name = file.read().1.clone();
    let lang = domain::language(&name);
    let cols = width + 2;
    let mark = if dirty() { " *" } else { "" };

    rsx! {
        document::Stylesheet { href: asset!("/assets/tailwind.css") }
        document::Meta { name: "viewport", content: "width=device-width, initial-scale=1" }
        div { class: if dark() { "dark" } else { "" },
        div { class: "flex h-dvh flex-col bg-slate-50 text-slate-900 dark:bg-slate-900 dark:text-slate-100 xl:text-lg",
            header { class: "flex flex-wrap items-center gap-1 border-b border-slate-500/30 px-3 py-1",
                svg { view_box: "0 0 24 24", width: "28", height: "28", fill: "none", stroke: "#14b8a6", stroke_width: "2",
                    path { d: "M5 3h10l4 4v14H5z M10 11l-3 3 3 3 M14 11l3 3-3 3" } }
                h1 { class: "mr-auto font-bold", "exampleapp" }
                Btn { label: "New", onclick: move |_| { stash(); if file.peek().0.is_empty() { buf.write().edit(String::new()); } else { buf.set(Buffer::default()); } file.set((String::new(), "untitled.txt".into())); dirty.set(false); } }
                Btn { label: "Open", onclick: move |_| data::pick() }
                Btn { label: "Save", onclick: move |_| { spawn(save()); } }
                Btn { label: "Save as", onclick: move |_| data::save_as(file.peek().1.clone(), buf.peek().text.clone()) }
                Btn { label: "Undo", onclick: move |_| { buf.write().undo(); dirty.set(true); } }
                Btn { label: "Redo", onclick: move |_| { buf.write().redo(); dirty.set(true); } }
                Btn { label: if auto() { "Autosave on" } else { "Autosave off" }, onclick: move |_| { auto.toggle(); data::put("manual".into(), if auto() { "".into() } else { "1".into() }); } }
                Btn { label: if dark() { "Light" } else { "Dark" }, onclick: move |_| { dark.toggle(); data::put("light".into(), if dark() { "".into() } else { "1".into() }); } }
            }
            div { class: "flex flex-wrap items-center gap-2 px-3 py-1",
                input { class: "min-w-0 flex-1 rounded border border-slate-500/40 bg-transparent px-2 py-1", placeholder: "Find", value: "{find}", oninput: move |e| find.set(e.value()) }
                input { class: "min-w-0 flex-1 rounded border border-slate-500/40 bg-transparent px-2 py-1", placeholder: "Replace with", value: "{repl}", oninput: move |e| repl.set(e.value()) }
                span { "{hits} found" }
                Btn { label: "Replace all", onclick: move |_| if hits > 0 { let new = buf.peek().text.replace(find.peek().as_str(), &repl.peek()); buf.write().edit(new); dirty.set(true); } }
            }
            main { class: "flex flex-1 items-start overflow-auto font-mono leading-6",
                pre { class: "sticky left-0 select-none bg-slate-200 px-2 text-right text-slate-500 dark:bg-slate-800", "{numbers}" }
                textarea { class: "shrink-0 grow resize-none overflow-hidden whitespace-pre px-2 outline-none", wrap: "off", spellcheck: "false", "autocapitalize": "off",
                    rows: "{lines}", style: "min-width:{cols}ch", value: "{text}",
                    oninput: move |e| { buf.write().edit(e.value()); dirty.set(true); } }
            }
            footer { class: "flex gap-4 border-t border-slate-500/30 px-3 py-1 text-sm",
                span { class: "mr-auto truncate", "{name}{mark}" } span { "{lang}" } span { "{lines} lines" } span { role: "status", "{status}" }
            }
        } }
    }
}
