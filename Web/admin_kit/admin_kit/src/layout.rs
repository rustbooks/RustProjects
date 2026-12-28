//! Route-agnostic admin layout. Each project only supplies a LayoutConfig.
use crate::{Dark, form::Check, ui::*};
use dioxus::prelude::*;

#[derive(Clone, PartialEq)]
pub struct MenuItem { pub label: &'static str, pub icon: &'static str, pub path: &'static str, pub badge: &'static str, pub children: Vec<(&'static str, &'static str)> }

#[derive(Clone, PartialEq)]
pub struct LayoutConfig {
    pub brand: &'static str, pub user: &'static str, pub role: &'static str,
    pub footer: &'static str, pub version: &'static str, pub menu: Vec<MenuItem>,
    pub messages: Vec<&'static str>, pub notifications: Vec<&'static str>,
}

const ITEM: &str = "flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left transition hover:bg-white/10 hover:text-white";
const ACTIVE: &str = "bg-linear-to-r from-blue-600 to-indigo-500 text-white shadow-lg shadow-blue-900/40";

#[component]
fn NavGroup(item: MenuItem, current: String, mini: Signal<bool>, searching: bool) -> Element {
    let inside = item.children.iter().any(|c| c.1 == current);
    let mut open = use_signal(|| inside);
    let show = open() || searching;
    let hide = if mini() { "lg:hidden" } else { "" };
    rsx! {
        button { r#type: "button", class: ITEM, title: item.label, aria_expanded: show,
            onclick: move |e| { e.stop_propagation(); if mini() { mini.set(false); open.set(true); } else { open.toggle(); } },
            Icon { d: item.icon }
            span { class: "flex-1 {hide}", "{item.label}" }
            span { class: if show { "rotate-90 {hide}" } else { "{hide}" }, Icon { d: icon::CHEVRON } }
        }
        if show {
            div { class: "ml-5 border-l border-white/10 pl-2 {hide}",
                for (label, path) in item.children {
                    Link { key: "{path}", to: path, class: if current == path { "{ITEM} {ACTIVE}" } else { "{ITEM}" }, "{label}" }
                }
            }
        }
    }
}

#[component]
pub fn AdminLayout(config: LayoutConfig, current: String, children: Element) -> Element {
    let mut mobile = use_signal(|| false);
    let mut mini = use_signal(|| false);
    let mut settings = use_signal(|| false);
    let mut query = use_signal(String::new);
    let mut dark = use_context::<Dark>().0;
    let q = query().to_lowercase();
    let title = config.menu.iter().find_map(|m| if m.path == current { Some(m.label) } else { m.children.iter().find(|c| c.1 == current).map(|c| c.0) }).unwrap_or("Page");
    let items: Vec<MenuItem> = config.menu.iter().filter(|m| m.label.to_lowercase().contains(&q) || m.children.iter().any(|c| c.0.to_lowercase().contains(&q))).cloned().collect();
    let none = items.is_empty();
    let hide = if mini() { "lg:hidden" } else { "" };
    let width = if mini() { "lg:w-20" } else { "" };
    let pad = if mini() { "lg:pl-20" } else { "lg:pl-64" };
    let slide = if mobile() { "visible translate-x-0" } else { "invisible -translate-x-full" };
    let initial = config.user.chars().next().unwrap_or('U');
    let btn = "inline-flex h-10 w-10 items-center justify-center rounded-xl hover:bg-slate-100 dark:hover:bg-slate-800";
    rsx! {
        if mobile() { div { class: "fixed inset-0 z-30 bg-slate-950/60 lg:hidden", onclick: move |_| mobile.set(false) } }
        aside { class: "fixed inset-y-0 left-0 z-40 flex w-64 flex-col bg-linear-to-b from-slate-900 to-indigo-950 text-slate-300 transition-all duration-300 lg:visible lg:translate-x-0 {slide} {width}",
            div { class: "flex h-16 items-center gap-3 px-5 text-lg font-bold text-white",
                span { class: "grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-linear-to-br from-blue-500 to-violet-500", Icon { d: icon::GRID } }
                span { class: "{hide}", "{config.brand}" }
            }
            div { class: "px-3 pb-2 {hide}",
                input { class: "w-full rounded-xl bg-white/10 px-3 py-2 text-sm placeholder:text-slate-400", r#type: "search", placeholder: "Search menu", aria_label: "Search menu", value: "{query}", oninput: move |e| query.set(e.value()) }
            }
            nav { class: "flex-1 space-y-1 overflow-y-auto px-3 pb-4", onclick: move |_| mobile.set(false),
                for item in items {
                    if item.children.is_empty() {
                        Link { key: "{item.label}", to: item.path, title: item.label, class: if current == item.path { "{ITEM} {ACTIVE}" } else { "{ITEM}" },
                            Icon { d: item.icon }
                            span { class: "flex-1 {hide}", "{item.label}" }
                            if !item.badge.is_empty() { span { class: "rounded-full bg-rose-500 px-2 text-xs text-white {hide}", "{item.badge}" } }
                        }
                    } else {
                        NavGroup { key: "{item.label}", item: item.clone(), current: current.clone(), mini, searching: !q.is_empty() }
                    }
                }
                if none { p { class: "p-3 text-sm", "No menu item matches." } }
            }
        }
        div { class: "flex min-h-screen flex-col transition-all duration-300 {pad}",
            header { class: "sticky top-0 z-20 flex h-16 items-center gap-1 border-b border-slate-200 bg-white px-3 dark:border-slate-800 dark:bg-slate-900",
                button { class: "{btn} lg:hidden", aria_label: "Open menu", onclick: move |_| mobile.set(true), Icon { d: icon::MENU } }
                button { class: "{btn} max-lg:hidden", aria_label: "Toggle sidebar", onclick: move |_| { mini.toggle(); query.set(String::new()); }, Icon { d: icon::MENU } }
                nav { class: "mr-auto truncate text-sm", aria_label: "Breadcrumb",
                    Link { to: "/", class: "text-slate-500 max-sm:hidden", "Home / " }
                    span { class: "font-semibold", "{title}" }
                }
                for (name, path, list) in [("Messages", icon::MAIL, config.messages), ("Notifications", icon::BELL, config.notifications)] {
                    Dropdown { key: "{name}", label: name,
                        trigger: rsx! { Icon { d: path } if !list.is_empty() { span { class: "absolute right-1 top-1 rounded-full bg-rose-500 px-1 text-[10px] text-white", "{list.len()}" } } },
                        p { class: "border-b border-slate-200 p-3 font-semibold dark:border-slate-700", "{name}" }
                        for text in list { p { class: "p-3 text-sm", "{text}" } }
                    }
                }
                button { class: "{btn} max-sm:hidden", aria_label: "Full screen", onclick: move |_| { document::eval("document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen()"); }, Icon { d: icon::EXPAND } }
                button { class: btn, aria_label: "Toggle dark mode", onclick: move |_| dark.toggle(), Icon { d: if dark() { icon::SUN } else { icon::MOON } } }
                button { class: btn, aria_label: "Settings", onclick: move |_| settings.set(true), Icon { d: icon::SLIDERS } }
                Dropdown { label: "Account",
                    trigger: rsx! { span { class: "grid h-8 w-8 place-items-center rounded-full bg-linear-to-br from-blue-600 to-violet-600 font-bold text-white", "{initial}" } },
                    div { class: "p-4",
                        p { class: "font-semibold", "{config.user}" }
                        p { class: "text-sm text-slate-500", "{config.role}" }
                        Link { to: "/login", class: "mt-3 block rounded-lg bg-slate-100 p-2 text-center dark:bg-slate-700", "Sign out" }
                    }
                }
            }
            main { class: "flex-1 space-y-5 p-4 md:p-6", {children} }
            footer { class: "flex flex-wrap justify-between gap-2 border-t border-slate-200 bg-white px-6 py-4 text-sm text-slate-500 dark:border-slate-800 dark:bg-slate-900",
                span { "{config.footer}" }
                span { "Version {config.version}" }
            }
        }
        Drawer { open: settings, title: "Settings",
            div { class: "space-y-4", Check { label: "Dark mode", checked: dark, switch: true } Check { label: "Mini sidebar (desktop)", checked: mini, switch: true } }
        }
    }
}
