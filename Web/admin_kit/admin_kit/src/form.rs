//! Reusable form fields.
use crate::{ui::INPUT, validate::*};
use dioxus::prelude::*;

#[component]
pub fn Input(
    label: String,
    value: Signal<String>,
    #[props(default = "text".to_string())] kind: String,
    #[props(default)] prefix: String,
    #[props(default)] suffix: String,
    #[props(default)] error: String,
    #[props(default)] disabled: bool,
    #[props(default)] readonly: bool,
    #[props(default)] rules: Vec<Rule>,
    #[props(default = 256)] max: usize,
    #[props(default = "off".to_string())] autocomplete: String,
) -> Element {
    let mut touched = use_signal(|| false);
    let error = if error.is_empty() && touched() { check(&value(), &rules) } else { error };
    let addon = "border border-slate-300 bg-slate-100 px-3 py-1.5 dark:border-slate-600 dark:bg-slate-700";
    let left = if prefix.is_empty() { "" } else { "rounded-l-none" };
    let right = if suffix.is_empty() { "" } else { "rounded-r-none" };
    let bad = if error.is_empty() { "" } else { "border-[#dc3545]!" };
    rsx! {
        label { class: "block",
            span { class: "mb-1 block", "{label}" }
            span { class: "flex",
                if !prefix.is_empty() { span { class: "{addon} rounded-l-md border-r-0", "{prefix}" } }
                input { class: "{INPUT} min-w-0 {left} {right} {bad}", r#type: "{kind}", value: "{value}", disabled, readonly, aria_invalid: !error.is_empty(), maxlength: "{max}", autocomplete: "{autocomplete}", onblur: move |_| touched.set(true), oninput: move |e| value.set(e.value()) }
                if !suffix.is_empty() { span { class: "{addon} rounded-r-md border-l-0", "{suffix}" } }
            }
            if !error.is_empty() { span { class: "text-sm text-[#dc3545]", "{error}" } }
        }
    }
}

#[component]
pub fn Select(label: String, value: Signal<String>, options: Vec<String>) -> Element {
    rsx! {
        label { class: "block",
            span { class: "mb-1 block", "{label}" }
            select { class: INPUT, onchange: move |e| value.set(e.value()),
                for o in options { option { value: "{o}", selected: value() == o, "{o}" } }
            }
        }
    }
}

#[component]
pub fn Check(label: String, checked: Signal<bool>, #[props(default)] switch: bool, #[props(default)] disabled: bool) -> Element {
    let look = if switch { "h-5 w-9 appearance-none rounded-full bg-slate-400 bg-[radial-gradient(circle,white_45%,transparent_50%)] bg-[length:1.25rem_1.25rem] bg-left bg-no-repeat checked:bg-[#0d6efd] checked:bg-right" } else { "h-4 w-4 accent-[#0d6efd]" };
    rsx! {
        label { class: "flex items-center gap-2",
            input { r#type: "checkbox", class: look, checked: checked(), disabled, onchange: move |e| checked.set(e.checked()) }
            "{label}"
        }
    }
}
