use crate::{Route, form::Input, gradient, ui::*, validate::*};
use dioxus::prelude::*;

fn orders() -> Vec<Vec<String>> {
    ["101,Asha,Paid,1200", "102,Ravi,Pending,450", "103,Meera,Paid,980", "104,John,Failed,75",
     "105,Sara,Paid,2300", "106,Imran,Pending,640", "107,Neha,Paid,310"]
        .iter().map(|r| r.split(',').map(String::from).collect()).collect()
}

#[component]
pub fn OrderTable() -> Element {
    let columns: Vec<String> = ["Order", "Customer", "Status", "Amount"].map(String::from).to_vec();
    rsx! { DataTable { columns, rows: orders() } }
}

#[component]
pub fn Dashboard() -> Element {
    rsx! {
        h1 { class: "text-2xl", "Dashboard" }
        div { class: "grid gap-4 sm:grid-cols-2 xl:grid-cols-4",
            StatBox { value: "150", label: "New orders", color: "from-blue-600 to-indigo-600", path: "/tables" }
            StatBox { value: "53%", label: "Bounce rate", color: "from-emerald-600 to-teal-700", icon: icon::TABLE }
            StatBox { value: "44", label: "New users", color: "from-amber-600 to-orange-700", icon: icon::BELL }
            StatBox { value: "65", label: "Unique visitors", color: "from-rose-600 to-pink-700", icon: icon::HOME }
        }
        div { class: "grid gap-4 lg:grid-cols-2",
            Card { title: "Monthly sales",
                div { class: "flex h-40 items-end gap-2",
                    for (m, h) in [("Jan", 40), ("Feb", 65), ("Mar", 50), ("Apr", 80), ("May", 60), ("Jun", 95)] {
                        div { class: "flex h-full flex-1 flex-col items-center justify-end text-xs",
                            div { class: "w-full rounded-t bg-blue-600", height: "{h}%", title: "{h}" }
                            "{m}"
                        }
                    }
                }
            }
            Card { title: "Goals",
                Progress { label: "Products added", percent: 80 }
                Progress { label: "Purchases", percent: 62 }
                Progress { label: "Inquiries", percent: 45 }
            }
        }
        Card { title: "Latest orders", OrderTable {} }
    }
}

#[component]
pub fn Login() -> Element {
    let email = use_signal(String::new);
    let password = use_signal(String::new);
    let mut tried = use_signal(|| false);
    let nav = use_navigator();
    let rules = [Rule::Required, Rule::Email];
    let email_error = if tried() { check(&email(), &rules) } else { String::new() };
    let pass_error = if tried() { check(&password(), &[Rule::Required]) } else { String::new() };
    rsx! {
        div { class: "grid min-h-screen place-items-center p-4 {gradient::NIGHT}",
            div { class: "w-full max-w-sm text-slate-800 dark:text-slate-100",
                Card { title: "Sign in to AdminKit", fixed: true,
                    form { class: "space-y-3", novalidate: true,
                        onsubmit: move |e| {
                            e.prevent_default();
                            tried.set(true);
                            if check(&email(), &rules).is_empty() && !password().is_empty() { nav.push(Route::Dashboard {}); }
                        },
                        Input { label: "Email", kind: "email", value: email, autocomplete: "username", rules: rules.to_vec(), error: email_error }
                        Input { label: "Password", kind: "password", value: password, autocomplete: "current-password", max: 128, rules: vec![Rule::Required], error: pass_error }
                        p { class: "text-sm text-slate-500", "Demo only: no authentication is connected." }
                        Button { kind: "submit", block: true, class: gradient::OCEAN, "Sign in" }
                    }
                }
            }
        }
    }
}

#[component]
pub fn NotFound(path: Vec<String>) -> Element {
    let path = path.join("/");
    rsx! {
        div { class: "p-10 text-center",
            h1 { class: "text-3xl", "Page not found" }
            p { class: "my-3", "Nothing exists at /{path}." }
            Link { to: Route::Dashboard {}, class: "text-blue-600 underline", "Go to dashboard" }
        }
    }
}
