//! Alerts, toasts and dialogs. Auto-close uses a CSS animation, so no timer crate is needed.
use crate::{ui::*, validate::*};
use dioxus::prelude::*;

/// Shrinking bar that calls `on_done` when it ends. Pauses while the parent `group` is hovered.
#[component]
pub fn Countdown(ms: u32, on_done: EventHandler<()>) -> Element {
    rsx! { div { class: "h-1 origin-left bg-current opacity-50 [animation:countdown_var(--t)_linear_forwards] group-hover:[animation-play-state:paused]", style: "--t:{ms}ms", onanimationend: move |_| on_done.call(()) } }
}

#[component]
pub fn Alert(
    #[props(default)] color: Color,
    title: String,
    #[props(default)] dismissible: bool,
    #[props(default)] auto_close_ms: u32,
    #[props(default)] on_close: EventHandler<()>,
    children: Element,
) -> Element {
    let mut open = use_signal(|| true);
    if !open() { return rsx! {}; }
    let mut close = move || { open.set(false); on_close.call(()); };
    rsx! {
        div { class: "group overflow-hidden rounded-xl border {color.solid()}", role: "alert",
            div { class: "flex items-start gap-3 p-4",
                div { class: "flex-1", strong { class: "block", "{title}" } {children} }
                if dismissible { button { r#type: "button", class: "px-2", aria_label: "Dismiss", onclick: move |_| close(), "✕" } }
            }
            if auto_close_ms > 0 { Countdown { ms: auto_close_ms, on_done: move |_| close() } }
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct Toast { id: u64, color: Color, title: String, ms: u32 }

#[derive(Clone, Copy)]
pub struct Toaster { list: Signal<Vec<Toast>>, next: Signal<u64> }

impl Toaster {
    /// `ms = 0` keeps the toast until it is dismissed.
    pub fn show(&mut self, color: Color, title: &str, ms: u32) {
        let id = *self.next.peek();
        self.next.set(id + 1);
        self.list.write().push(Toast { id, color, title: title.to_string(), ms });
    }
}

#[component]
pub fn ToastProvider(children: Element) -> Element {
    let mut list = use_signal(Vec::<Toast>::new);
    let next = use_signal(|| 0);
    use_context_provider(|| Toaster { list, next });
    rsx! {
        {children}
        div { class: "pointer-events-none fixed inset-x-3 top-20 z-[60] space-y-2 sm:left-auto sm:w-80", aria_live: "polite",
            for t in list() {
                div { key: "{t.id}", class: "pointer-events-auto shadow-lg",
                    Alert { color: t.color, title: t.title, dismissible: true, auto_close_ms: t.ms, on_close: move |_| list.write().retain(|x| x.id != t.id) }
                }
            }
        }
    }
}

/// Base box: closes by its buttons or Escape, not by clicking outside.
#[component]
pub fn Dialog(open: Signal<bool>, title: String, #[props(default = true)] focus_panel: bool, children: Element) -> Element {
    if !open() { return rsx! {}; }
    rsx! {
        div { class: "fixed inset-0 z-50 grid place-items-center bg-slate-950/60 p-4", onkeydown: move |e| if e.key() == Key::Escape { open.set(false) },
            div { class: "group max-h-full w-full max-w-sm overflow-y-auto rounded-2xl bg-white p-5 text-slate-800 shadow-2xl dark:bg-slate-800 dark:text-slate-100",
                role: "alertdialog", aria_modal: "true", aria_label: "{title}", tabindex: "-1",
                onmounted: move |e| async move { if focus_panel { let _ = e.set_focus(true).await; } },
                h2 { class: "mb-3 text-lg font-semibold", "{title}" }
                {children}
            }
        }
    }
}

#[component]
pub fn AlertDialog(open: Signal<bool>, title: String, message: String, #[props(default)] auto_close_ms: u32) -> Element {
    rsx! {
        Dialog { open, title,
            p { class: "mb-4", "{message}" }
            Button { block: true, onclick: move |_| open.set(false), "OK" }
            if auto_close_ms > 0 { Countdown { ms: auto_close_ms, on_done: move |_| open.set(false) } }
        }
    }
}

#[component]
pub fn ConfirmDialog(open: Signal<bool>, title: String, message: String, on_confirm: EventHandler<()>, #[props(default = Color::Danger)] color: Color) -> Element {
    rsx! {
        Dialog { open, title,
            p { class: "mb-4", "{message}" }
            div { class: "flex justify-end gap-2",
                Button { color: Color::Secondary, onclick: move |_| open.set(false), "Cancel" }
                Button { color, onclick: move |_| { open.set(false); on_confirm.call(()); }, "Confirm" }
            }
        }
    }
}

#[component]
pub fn PromptDialog(open: Signal<bool>, title: String, label: String, rules: Vec<Rule>, on_submit: EventHandler<String>) -> Element {
    rsx! { Dialog { open, title, focus_panel: false, PromptForm { open, label, rules, on_submit } } }
}

// Separate component so the typed text resets each time the box opens.
#[component]
fn PromptForm(open: Signal<bool>, label: String, rules: Vec<Rule>, on_submit: EventHandler<String>) -> Element {
    let mut value = use_signal(String::new);
    let mut tried = use_signal(|| false);
    let error = if tried() { check(&value(), &rules) } else { String::new() };
    rsx! {
        form { class: "space-y-3", novalidate: true,
            onsubmit: move |e| {
                e.prevent_default();
                tried.set(true);
                if check(&value(), &rules).is_empty() { open.set(false); on_submit.call(value()); }
            },
            label { class: "block", "{label}"
                input { class: INPUT, maxlength: "256", value: "{value}", oninput: move |e| value.set(e.value()), onmounted: move |e| async move { let _ = e.set_focus(true).await; } }
            }
            if !error.is_empty() { p { class: "text-sm text-[#dc3545]", "{error}" } }
            div { class: "flex justify-end gap-2",
                Button { color: Color::Secondary, onclick: move |_| open.set(false), "Cancel" }
                Button { kind: "submit", "Save" }
            }
        }
    }
}
