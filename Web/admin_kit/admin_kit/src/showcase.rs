use crate::{form::*, gradient, validate::*, pages::OrderTable, ui::*};
use dioxus::prelude::*;

fn strings(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }

#[component]
pub fn Forms() -> Element {
    let email = use_signal(String::new);
    let password = use_signal(String::new);
    let user = use_signal(String::new);
    let amount = use_signal(String::new);
    let fixed = use_signal(|| "Read-only value".to_string());
    let choice = use_signal(|| "Option 1".to_string());
    let agree = use_signal(|| false);
    let toggle = use_signal(|| true);
    let off = use_signal(|| false);
    let mut radio = use_signal(|| 1);
    let mut range = use_signal(|| "50".to_string());
    let mut tried = use_signal(|| false);
    let email_error = if tried() { check(&email(), &[Rule::Required, Rule::Email]) } else { String::new() };
    let pass_error = if tried() { check(&password(), &[Rule::Required, Rule::Password]) } else { String::new() };
    let ok = tried() && email_error.is_empty() && pass_error.is_empty() && agree();
    rsx! {
        div { class: "grid items-start gap-4 lg:grid-cols-2",
            Card { title: "Quick example",
                form { class: "space-y-3", novalidate: true, onsubmit: move |e| { e.prevent_default(); tried.set(true); },
                    Input { label: "Email address", kind: "email", value: email, error: email_error }
                    Input { label: "Password", kind: "password", value: password, error: pass_error }
                    label { class: "block", "File input" input { class: INPUT, r#type: "file" } }
                    Check { label: "Check me out", checked: agree }
                    if tried() && !agree() { p { class: "text-sm text-[#dc3545]", "Tick the box to continue." } }
                    if ok { p { role: "status", class: "text-[#198754]", "All fields are valid. Nothing is saved yet." } }
                    Button { kind: "submit", "Submit" }
                }
            }
            Card { title: "Input group",
                div { class: "space-y-3",
                    Input { label: "Username", prefix: "@", value: user, rules: vec![Rule::Username] }
                    Input { label: "Amount", prefix: "$", suffix: ".00", kind: "number", value: amount, rules: vec![Rule::Range(0.0, 1_000_000.0)] }
                }
            }
            Card { title: "Selects, range and file",
                div { class: "space-y-3",
                    Select { label: "Select", value: choice, options: strings(&["Option 1", "Option 2", "Option 3"]) }
                    label { class: "block", "Multiple select" select { class: INPUT, multiple: true, option { "Red" } option { "Green" } option { "Blue" } } }
                    label { class: "block", "Textarea" textarea { class: INPUT, rows: 3 } }
                    label { class: "block", "Range: {range}" input { class: "w-full", r#type: "range", value: "{range}", oninput: move |e| range.set(e.value()) } }
                    label { class: "block", "Colour " input { r#type: "color", value: "#0d6efd" } }
                }
            }
            Card { title: "Checks, radios and switches",
                div { class: "space-y-2",
                    Check { label: "Disabled checkbox", checked: off, disabled: true }
                    Check { label: "Switch", checked: toggle, switch: true }
                    fieldset { class: "flex flex-wrap gap-4",
                        legend { "Inline radios" }
                        for n in 1..=3 {
                            label { class: "flex items-center gap-1", input { r#type: "radio", name: "r", checked: radio() == n, onchange: move |_| radio.set(n) } "Option {n}" }
                        }
                    }
                }
            }
            Card { title: "Disabled, read-only and floating label",
                div { class: "space-y-3",
                    Input { label: "Disabled", value: user, disabled: true }
                    Input { label: "Read-only", value: fixed, readonly: true }
                    div { class: "relative",
                        input { id: "float", class: "{INPUT} peer pb-1 pt-5", placeholder: " " }
                        label { r#for: "float", class: "pointer-events-none absolute left-3 top-1 text-xs text-slate-500 transition-all peer-placeholder-shown:top-3 peer-placeholder-shown:text-base peer-focus:top-1 peer-focus:text-xs", "Floating label" }
                    }
                }
            }
            Card { title: "Horizontal form",
                div { class: "grid items-center gap-3 sm:grid-cols-[7rem_1fr]",
                    label { r#for: "he", "Email" } input { id: "he", class: INPUT, r#type: "email" }
                    label { r#for: "hp", "Password" } input { id: "hp", class: INPUT, r#type: "password" }
                }
            }
        }
    }
}

#[component]
pub fn Tables() -> Element {
    let tasks = [("Update software", 55, Color::Danger), ("Clean database", 70, Color::Warning), ("Cron job running", 30, Color::Primary), ("Fix bugs", 90, Color::Success)];
    rsx! {
        div { class: "grid items-start gap-4 xl:grid-cols-2",
            for (title, bordered, striped, small) in [("Bordered table", true, false, false), ("Condensed table", false, false, true), ("Striped table", false, true, false), ("Simple table", false, false, false)] {
                Card { title,
                    Table { columns: strings(&["#", "Task", "Progress", "Label"]), bordered, striped, small,
                        for (i, (task, pct, color)) in tasks.into_iter().enumerate() {
                            tr {
                                td { "{i + 1}." }
                                td { "{task}" }
                                td { div { class: "h-2 min-w-24 rounded bg-slate-300", div { class: "h-2 rounded {color.solid()}", width: "{pct}%" } } }
                                td { Badge { color, "{pct}%" } }
                            }
                        }
                    }
                }
            }
        }
        Card { title: "Data table", OrderTable {} }
    }
}

#[component]
pub fn Elements() -> Element {
    let mut open = use_signal(|| false);
    let mut busy = use_signal(|| false);
    rsx! {
        for (title, outline) in [("Buttons", false), ("Outline buttons", true)] {
            Card { title,
                div { class: "flex flex-wrap gap-2",
                    for color in Color::ALL { Button { color, outline, "{color:?}" } }
                }
            }
        }
        Card { title: "Sizes, states and groups",
            div { class: "flex flex-wrap items-center gap-2",
                Button { size: "lg", "Large" }
                Button { "Default" }
                Button { size: "sm", "Small" }
                Button { disabled: true, "Disabled" }
                Button { loading: busy(), onclick: move |_| busy.set(true), "Show loading" }
                Button { color: Color::Secondary, onclick: move |_| busy.set(false), "Reset" }
                div { class: "inline-flex [&>button]:rounded-none [&>button:first-child]:rounded-l-md [&>button:last-child]:rounded-r-md",
                    Button { outline: true, "Left" } Button { outline: true, "Middle" } Button { outline: true, "Right" }
                }
                Button { color: Color::Success, onclick: move |_| open.set(true), "Open modal" }
            }
            div { class: "mt-3", Button { block: true, "Block button" } }
        }
        Card { title: "Gradient backgrounds",
            div { class: "grid gap-3 sm:grid-cols-2 lg:grid-cols-4",
                for (name, bg) in gradient::ALL { div { class: "rounded-xl p-6 font-semibold {bg}", "{name}" } }
            }
        }
        Modal { open, title: "Example modal", "Press Escape, Close, or click outside to dismiss." }
    }
}
