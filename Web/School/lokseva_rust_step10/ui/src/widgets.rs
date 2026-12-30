use dioxus::prelude::*;

#[component]
pub fn Modal(title: String, onclose: EventHandler<()>, children: Element) -> Element {
    rsx! {
        div { class: "fixed inset-0 z-40 flex items-end justify-center bg-black/50 p-2 sm:items-center",
            div { class: "max-h-[92vh] w-full max-w-3xl overflow-y-auto rounded-lg bg-white shadow-2xl dark:bg-slate-800",
                role: "dialog", "aria-modal": "true", "aria-label": "{title}",
                div { class: "flex items-center justify-between border-b border-slate-200 px-4 py-3 dark:border-slate-700",
                    h3 { class: "text-lg font-semibold", "{title}" }
                    button { class: "btn btn-sm", "aria-label": "Close", onclick: move |_| onclose.call(()), "✕" }
                }
                div { class: "p-4", {children} }
            }
        }
    }
}

/// Messages starting with ✓ are successes; everything else is an error.
#[component]
pub fn Toast(toast: Signal<String>) -> Element {
    let ok = toast().starts_with('✓');
    rsx! {
        if !toast().is_empty() {
            div { role: "status", class: if ok { "fixed right-4 bottom-4 z-50 flex max-w-[90vw] items-center gap-3 rounded-lg bg-green-700 px-4 py-3 text-white shadow-xl" }
                    else { "fixed right-4 bottom-4 z-50 flex max-w-[90vw] items-center gap-3 rounded-lg bg-red-700 px-4 py-3 text-white shadow-xl" },
                span { "{toast}" }
                button { "aria-label": "Dismiss", onclick: move |_| toast.set(String::new()), "✕" }
            }
        }
    }
}

/// Text box in DD-MM-YYYY with a calendar. The value is stored as YYYY-MM-DD once
/// complete; until then the typed text is passed on, so validation can report it.
#[component]
pub fn DateInput(value: String, onchange: EventHandler<String>) -> Element {
    let initial = shared::show_date(&value);
    let mut text = use_signal(move || initial);
    let id = use_hook(|| format!("cal{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let open = format!("const e=document.getElementById('{id}'); try {{ e.showPicker() }} catch(x) {{ e.focus(); e.click() }}");
    rsx! {
        div { class: "relative flex gap-1",
            input { class: "input", inputmode: "numeric", placeholder: "DD-MM-YYYY", maxlength: "10", value: "{text}",
                oninput: move |e| {
                    let t = e.value();
                    text.set(t.clone());
                    onchange.call(if t.len() == 10 { shared::to_iso(&t).unwrap_or(t) } else { t });
                }
            }
            button { r#type: "button", class: "btn mt-1", "aria-label": "Open calendar", onclick: move |e| { e.prevent_default(); document::eval(&open); }, "📅" }
            // The browser's calendar; the chosen day appears in the box as DD-MM-YYYY.
            input { id: "{id}", r#type: "date", tabindex: "-1", "aria-hidden": "true", class: "pointer-events-none absolute right-0 bottom-0 h-0 w-0 opacity-0",
                value: shared::to_iso(&text()).unwrap_or_default(),
                onchange: move |e| {
                    let iso = e.value();
                    text.set(shared::show_date(&iso));
                    onchange.call(iso);
                }
            }
        }
    }
}

static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Month box in MM-YYYY with a calendar. Passes on YYYY-MM, or "" while incomplete.
#[component]
pub fn MonthInput(onchange: EventHandler<String>) -> Element {
    let mut text = use_signal(String::new);
    let id = use_hook(|| format!("cal{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let open = format!("const e=document.getElementById('{id}'); try {{ e.showPicker() }} catch(x) {{ e.focus(); e.click() }}");
    let month = |t: &str| if t.len() == 7 { shared::to_iso(&format!("01-{t}")).map(|d| d[..7].to_string()).unwrap_or_default() } else { String::new() };
    rsx! {
        div { class: "relative flex gap-1",
            input { class: "input", inputmode: "numeric", placeholder: "MM-YYYY", maxlength: "7", value: "{text}",
                oninput: move |e| { let t = e.value(); text.set(t.clone()); onchange.call(month(&t)); } }
            button { r#type: "button", class: "btn mt-1", "aria-label": "Open month calendar", onclick: move |e| { e.prevent_default(); document::eval(&open); }, "📅" }
            input { id: "{id}", r#type: "month", tabindex: "-1", "aria-hidden": "true", class: "pointer-events-none absolute right-0 bottom-0 h-0 w-0 opacity-0",
                value: month(&text()),
                onchange: move |e| {
                    let v = e.value();
                    text.set(if v.len() == 7 { format!("{}-{}", &v[5..], &v[..4]) } else { String::new() });
                    onchange.call(v);
                }
            }
        }
    }
}
