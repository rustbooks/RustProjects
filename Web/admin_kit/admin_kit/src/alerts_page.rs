use crate::{alerts::*, ui::*, validate::Rule};
use dioxus::prelude::*;

#[component]
pub fn Alerts() -> Element {
    let mut toast = use_toaster();
    let mut info = use_signal(|| false);
    let mut auto = use_signal(|| false);
    let mut confirm = use_signal(|| false);
    let mut prompt = use_signal(|| false);
    let mut shot = use_signal(|| 0);
    rsx! {
        Card { title: "Alerts with a close button",
            div { class: "space-y-2",
                for color in Color::ALL { Alert { key: "{color:?}", color, title: "{color:?} alert", dismissible: true, "Press ✕ to close." } }
            }
        }
        Card { title: "Toasts and self-closing alerts",
            div { class: "flex flex-wrap gap-2",
                Button { color: Color::Success, onclick: move |_| toast.show(Color::Success, "Saved (1 second)", 1000), "Success toast" }
                Button { color: Color::Danger, onclick: move |_| toast.show(Color::Danger, "Failed (2 seconds)", 2000), "Error toast" }
                Button { color: Color::Warning, onclick: move |_| toast.show(Color::Warning, "Stays until closed", 0), "Sticky toast" }
                Button { onclick: move |_| shot += 1, "Inline alert (2 seconds)" }
            }
            if shot() > 0 {
                for n in [shot()] { div { key: "{n}", class: "mt-3", Alert { color: Color::Info, title: "This closes by itself", auto_close_ms: 2000 } } }
            }
        }
        Card { title: "Dialog boxes",
            div { class: "flex flex-wrap gap-2",
                Button { onclick: move |_| info.set(true), "Alert box" }
                Button { onclick: move |_| auto.set(true), "Auto-close box" }
                Button { color: Color::Danger, onclick: move |_| confirm.set(true), "Confirm box" }
                Button { color: Color::Secondary, onclick: move |_| prompt.set(true), "Prompt box" }
            }
        }
        AlertDialog { open: info, title: "Notice", message: "Press OK to close." }
        AlertDialog { open: auto, title: "Done", message: "Closing in 2 seconds.", auto_close_ms: 2000 }
        ConfirmDialog { open: confirm, title: "Delete record?", message: "This cannot be undone.", on_confirm: move |_| toast.show(Color::Success, "Confirmed", 2000) }
        PromptDialog { open: prompt, title: "Rename", label: "New name", rules: vec![Rule::Required, Rule::MaxLen(40)], on_submit: move |name: String| toast.show(Color::Success, &format!("Renamed to {name}"), 2000) }
    }
}

fn use_toaster() -> Toaster { use_context() }
