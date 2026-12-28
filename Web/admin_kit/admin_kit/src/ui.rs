//! Reusable components. Copy this file into any Dioxus + Tailwind project.
use dioxus::prelude::*;

pub const INPUT: &str = "w-full rounded-md border border-slate-300 bg-white px-3 py-1.5 text-slate-800 dark:text-slate-100 focus:border-[#86b7fe] focus:outline-none focus:ring-4 focus:ring-[#0d6efd]/25 disabled:bg-slate-200 [&[readonly]]:bg-slate-100 dark:border-slate-600 dark:bg-slate-900 dark:disabled:bg-slate-700 dark:[&[readonly]]:bg-slate-800";

pub mod icon {
    pub const HOME: &str = "M3 11l9-8 9 8M5 10v10h14V10";
    pub const TABLE: &str = "M3 5h18v14H3zM3 10h18M9 10v9";
    pub const GRID: &str = "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z";
    pub const MENU: &str = "M4 6h16M4 12h16M4 18h16";
    pub const BELL: &str = "M6 16v-5a6 6 0 0112 0v5l2 2H4zM10 21h4";
    pub const MAIL: &str = "M3 6h18v12H3zM3 7l9 7 9-7";
    pub const SUN: &str = "M12 8a4 4 0 100 8 4 4 0 000-8M12 2v2M12 20v2M2 12h2M20 12h2";
    pub const MOON: &str = "M20 14A8 8 0 1110 4a7 7 0 0010 10z";
    pub const EXPAND: &str = "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5";
    pub const CHEVRON: &str = "M9 6l6 6-6 6";
    pub const SLIDERS: &str = "M4 7h10M18 7h2M4 17h4M12 17h8M14 4v6M8 14v6";
}

#[component]
pub fn Icon(d: String) -> Element {
    rsx! { svg { class: "h-5 w-5 shrink-0", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "1.8", stroke_linecap: "round", stroke_linejoin: "round", path { d: "{d}" } } }
}

#[component]
pub fn Card(title: String, #[props(default)] fixed: bool, #[props(default)] class: String, children: Element) -> Element {
    let mut shut = use_signal(|| false);
    rsx! {
        section { class: "rounded-2xl border border-slate-200 bg-white shadow-sm dark:border-slate-700 dark:bg-slate-800 {class}",
            div { class: "flex items-center justify-between border-b border-slate-100 px-5 py-3 dark:border-slate-700",
                h2 { class: "font-semibold", "{title}" }
                if !fixed { button { r#type: "button", class: "h-8 w-8 rounded-lg text-xl hover:bg-slate-100 dark:hover:bg-slate-700", aria_label: "Collapse card", aria_expanded: !shut(), onclick: move |_| shut.toggle(), if shut() { "+" } else { "−" } } }
            }
            div { class: if shut() { "hidden" } else { "p-5" }, {children} }
        }
    }
}

#[component]
pub fn StatBox(value: String, label: String, color: String, #[props(default = icon::GRID.to_string())] icon: String, #[props(default)] path: String) -> Element {
    rsx! {
        div { class: "relative overflow-hidden rounded-2xl bg-linear-to-br p-5 text-white shadow-lg {color}",
            div { class: "pointer-events-none absolute right-6 top-6 scale-[3] opacity-25", Icon { d: icon } }
            div { class: "text-3xl font-bold", "{value}" }
            div { "{label}" }
            if !path.is_empty() { Link { to: path.clone(), class: "mt-3 inline-block text-sm underline", "More info" } }
        }
    }
}

#[component]
pub fn Dropdown(label: String, trigger: Element, children: Element) -> Element {
    let mut open = use_signal(|| false);
    rsx! {
        div { class: "relative", onkeydown: move |e| if e.key() == Key::Escape { open.set(false) },
            button { r#type: "button", class: "relative inline-flex h-10 w-10 items-center justify-center rounded-xl hover:bg-slate-100 dark:hover:bg-slate-800", aria_label: "{label}", aria_expanded: open(), onclick: move |_| open.toggle(), {trigger} }
            if open() {
                div { class: "fixed inset-0 z-30", onclick: move |_| open.set(false) }
                div { class: "absolute right-0 z-40 mt-2 w-64 rounded-2xl border border-slate-200 bg-white shadow-xl max-sm:fixed max-sm:inset-x-3 max-sm:top-14 max-sm:w-auto dark:border-slate-700 dark:bg-slate-800", onclick: move |_| open.set(false), {children} }
            }
        }
    }
}

/// Slide-in panel from the right.
#[component]
pub fn Drawer(open: Signal<bool>, title: String, children: Element) -> Element {
    if !open() { return rsx! {}; }
    rsx! {
        div { class: "fixed inset-0 z-50 flex justify-end bg-slate-950/50", onclick: move |_| open.set(false), onkeydown: move |e| if e.key() == Key::Escape { open.set(false) },
            aside { class: "h-full w-72 max-w-full overflow-y-auto bg-white p-5 shadow-2xl dark:bg-slate-800", role: "dialog", aria_modal: "true", onclick: move |e| e.stop_propagation(),
                div { class: "mb-5 flex items-center justify-between",
                    h2 { class: "text-lg font-semibold", "{title}" }
                    button { class: "rounded-lg border border-slate-300 px-3 py-1", onmounted: move |e| async move { let _ = e.set_focus(true).await; }, onclick: move |_| open.set(false), "Close" }
                }
                {children}
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Color { #[default] Primary, Secondary, Success, Danger, Warning, Info, Light, Dark }

impl Color {
    pub const ALL: [Color; 8] = [Color::Primary, Color::Secondary, Color::Success, Color::Danger, Color::Warning, Color::Info, Color::Light, Color::Dark];
    pub fn solid(self) -> &'static str {
        match self {
            Color::Primary => "border-[#0d6efd] bg-[#0d6efd] text-white",
            Color::Secondary => "border-[#6c757d] bg-[#6c757d] text-white",
            Color::Success => "border-[#198754] bg-[#198754] text-white",
            Color::Danger => "border-[#dc3545] bg-[#dc3545] text-white",
            Color::Warning => "border-[#ffc107] bg-[#ffc107] text-black",
            Color::Info => "border-[#0dcaf0] bg-[#0dcaf0] text-black",
            Color::Light => "border-[#f8f9fa] bg-[#f8f9fa] text-black",
            Color::Dark => "border-[#212529] bg-[#212529] text-white",
        }
    }
    pub fn outline(self) -> &'static str {
        match self {
            Color::Primary => "border-[#0d6efd] text-[#0d6efd] hover:bg-[#0d6efd] hover:text-white",
            Color::Secondary => "border-[#6c757d] text-[#6c757d] hover:bg-[#6c757d] hover:text-white",
            Color::Success => "border-[#198754] text-[#198754] hover:bg-[#198754] hover:text-white",
            Color::Danger => "border-[#dc3545] text-[#dc3545] hover:bg-[#dc3545] hover:text-white",
            Color::Warning => "border-[#ffc107] text-[#997404] hover:bg-[#ffc107] hover:text-black",
            Color::Info => "border-[#0dcaf0] text-[#087990] hover:bg-[#0dcaf0] hover:text-black",
            Color::Light => "border-slate-300 text-slate-500 hover:bg-[#f8f9fa] hover:text-black",
            Color::Dark => "border-[#212529] text-[#212529] hover:bg-[#212529] hover:text-white dark:border-slate-300 dark:text-slate-200",
        }
    }
}

#[component]
pub fn Button(
    #[props(default)] color: Color,
    #[props(default)] outline: bool,
    #[props(default)] class: String,
    #[props(default = "md".to_string())] size: String,
    #[props(default)] block: bool,
    #[props(default)] disabled: bool,
    #[props(default)] loading: bool,
    #[props(default = "button".to_string())] kind: String,
    #[props(default)] onclick: EventHandler<()>,
    children: Element,
) -> Element {
    let style = if outline { color.outline() } else { color.solid() };
    let size = match size.as_str() { "lg" => "px-4 py-2 text-xl", "sm" => "px-2 py-1 text-sm", _ => "px-3 py-1.5" };
    let width = if block { "w-full justify-center" } else { "" };
    rsx! {
        button { r#type: "{kind}", disabled: disabled || loading, aria_busy: loading,
            class: "inline-flex items-center gap-2 rounded-md border hover:brightness-90 disabled:cursor-not-allowed disabled:opacity-65 {style} {size} {width} {class}",
            onclick: move |_| onclick.call(()),
            if loading { span { class: "h-4 w-4 animate-spin rounded-full border-2 border-current border-r-transparent" } }
            {children}
        }
    }
}

#[component]
pub fn Badge(#[props(default)] color: Color, children: Element) -> Element {
    rsx! { span { class: "rounded px-2 py-0.5 text-xs font-bold {color.solid()}", {children} } }
}

#[component]
pub fn Table(columns: Vec<String>, #[props(default)] bordered: bool, #[props(default)] striped: bool, #[props(default)] small: bool, children: Element) -> Element {
    let b = if bordered { "[&_th]:border [&_td]:border" } else { "[&_tr]:border-b" };
    let s = if striped { "[&_tbody_tr:nth-child(odd)]:bg-slate-100 dark:[&_tbody_tr:nth-child(odd)]:bg-slate-700/50" } else { "" };
    let pad = if small { "[&_th]:p-1 [&_td]:p-1 text-sm" } else { "[&_th]:p-2 [&_td]:p-2" };
    rsx! {
        div { class: "overflow-x-auto",
            table { class: "w-full whitespace-nowrap text-left [&_tr]:border-slate-200 [&_th]:border-slate-200 [&_td]:border-slate-200 dark:[&_tr]:border-slate-600 dark:[&_th]:border-slate-600 dark:[&_td]:border-slate-600 [&_tbody_tr:hover]:bg-slate-200! dark:[&_tbody_tr:hover]:bg-slate-700! {b} {s} {pad}",
                thead { tr { for c in columns { th { "{c}" } } } }
                tbody { {children} }
            }
        }
    }
}

#[component]
pub fn Progress(label: String, percent: u8) -> Element {
    let p = percent.min(100);
    rsx! {
        div { class: "mb-3",
            div { class: "mb-1 flex justify-between text-sm", span { "{label}" } span { "{p}%" } }
            div { class: "h-2 rounded bg-slate-200 dark:bg-slate-700",
                div { class: "h-2 rounded bg-blue-600", width: "{p}%" }
            }
        }
    }
}

#[component]
pub fn Modal(open: Signal<bool>, title: String, children: Element) -> Element {
    if !open() {
        return rsx! {};
    }
    rsx! {
        div { class: "fixed inset-0 z-50 grid place-items-center bg-black/50 p-4",
            onclick: move |_| open.set(false),
            onkeydown: move |e| if e.key() == Key::Escape { open.set(false) },
            div { class: "max-h-full w-full max-w-md overflow-y-auto rounded-lg bg-white p-5 dark:bg-slate-800",
                role: "dialog", aria_modal: "true", onclick: move |e| e.stop_propagation(),
                h2 { class: "mb-3 text-xl", "{title}" }
                div { class: "mb-4", {children} }
                button { class: "rounded bg-slate-600 px-4 py-2 text-white",
                    onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                    onclick: move |_| open.set(false), "Close"
                }
            }
        }
    }
}

/// Searchable, sortable, paginated table.
#[component]
pub fn DataTable(columns: Vec<String>, rows: Vec<Vec<String>>, #[props(default = 5)] page_size: usize) -> Element {
    let mut query = use_signal(String::new);
    let mut page = use_signal(|| 0usize);
    let mut per = use_signal(|| page_size);
    let mut sort = use_signal(|| (0usize, true));
    let (col, asc) = sort();
    let q = query().to_lowercase();
    let mut found: Vec<_> = rows.into_iter().filter(|r| r.iter().any(|c| c.to_lowercase().contains(&q))).collect();
    let key = |r: &Vec<String>| {
        let s = r.get(col).map(|s| s.to_lowercase()).unwrap_or_default();
        (s.parse::<f64>().unwrap_or(f64::INFINITY), s)
    };
    found.sort_by(|a, b| {
        let (a, b) = (key(a), key(b));
        let o = a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1));
        if asc { o } else { o.reverse() }
    });
    let size = per().max(1);
    let total = found.len();
    let pages = total.div_ceil(size).max(1);
    let p = page().min(pages - 1);
    let nav = "rounded border border-slate-300 px-3 py-1 disabled:opacity-40 dark:border-slate-600";
    rsx! {
        input { class: "{INPUT} mb-3 sm:max-w-xs", r#type: "search", placeholder: "Search", aria_label: "Search table", value: "{query}",
            oninput: move |e| { query.set(e.value()); page.set(0); }
        }
        label { class: "mb-3 ml-2 inline-block text-sm", "Rows "
            select { class: "rounded border border-slate-300 bg-white p-1 dark:bg-slate-900", onchange: move |e| { per.set(e.value().parse().unwrap_or(page_size)); page.set(0); },
                for n in [5usize, 10, 25] { option { value: "{n}", selected: n == size, "{n}" } }
            }
        }
        div { class: "overflow-x-auto",
            table { class: "w-full whitespace-nowrap text-left [&_th]:border [&_td]:border [&_tr]:border-slate-200 [&_th]:border-slate-200 [&_td]:border-slate-200 dark:[&_tr]:border-slate-600 dark:[&_th]:border-slate-600 dark:[&_td]:border-slate-600 [&_tbody_tr:nth-child(odd)]:bg-slate-100 dark:[&_tbody_tr:nth-child(odd)]:bg-slate-700/50",
                thead { tr { class: "border-b-2 border-slate-200 dark:border-slate-600",
                    for (i, c) in columns.into_iter().enumerate() {
                        th { class: "p-2",
                            button { onclick: move |_| { sort.set((i, !(col == i && asc))); page.set(0); },
                                "{c}"
                                if col == i { if asc { " ▲" } else { " ▼" } }
                            }
                        }
                    }
                } }
                tbody {
                    for row in found.into_iter().skip(p * size).take(size) {
                        tr { class: "border-b border-slate-100 dark:border-slate-700",
                            for cell in row { td { class: "p-2", "{cell}" } }
                        }
                    }
                }
            }
        }
        if total == 0 { p { class: "p-3 text-slate-500", "No matches. Try a different search." } }
        div { class: "mt-3 flex items-center justify-between text-sm",
            span { "{total} results, page {p + 1} of {pages}" }
            div { class: "flex gap-2",
                button { class: nav, disabled: p == 0, onclick: move |_| page.set(p.saturating_sub(1)), "Previous" }
                button { class: nav, disabled: p + 1 >= pages, onclick: move |_| page.set(p + 1), "Next" }
            }
        }
    }
}
