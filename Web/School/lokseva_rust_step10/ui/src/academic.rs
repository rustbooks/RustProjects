use dioxus::prelude::*;
use shared::*;
use crate::{api, widgets::{DateInput, Modal, MonthInput}};

const TH: &str = "px-3 py-2";
const HEAD: &str = "bg-slate-100 dark:bg-slate-700";
const TR: &str = "border-t border-slate-200 even:bg-slate-50 dark:border-slate-700 dark:even:bg-slate-800";

#[component]
fn Pick(label: &'static str, name: &'static str, options: Vec<String>, filter: Signal<Row>) -> Element {
    rsx! {
        label { class: "label", "{label}"
            select { class: "input", onchange: move |e| { filter.write().insert(name.into(), e.value()); },
                option { value: "", "All" }
                for o in options { option { value: "{o}", selected: filter().get(name) == Some(&o), "{o}" } }
            }
        }
    }
}

/// Year, class and division choosers.
#[component]
fn ClassFilter(filter: Signal<Row>) -> Element {
    let lists = use_resource(|| async {
        let mut years: Vec<String> = api::get("/students").await.unwrap_or_default().iter().map(|r| r["year"].clone()).collect();
        years.sort(); years.dedup();
        let divisions: Vec<String> = api::list("division").await.unwrap_or_default().iter().map(|r| r["name"].clone()).collect();
        (years, divisions)
    });
    let (years, divisions) = lists().unwrap_or_default();
    rsx! {
        Pick { label: "Academic year", name: "year", options: years, filter }
        Pick { label: "Class", name: "class", options: (1..=12).map(|c| c.to_string()).collect(), filter }
        Pick { label: "Stream", name: "admission_faculty", options: ["SCIENCE", "COMMERCE", "ARTS", "VOCATIONAL"].map(String::from).to_vec(), filter }
        Pick { label: "Division", name: "division", options: divisions, filter }
    }
}

#[component]
fn StudentTable(rows: Vec<Row>, picked: Option<Signal<Vec<String>>>) -> Element {
    let ids: Vec<String> = rows.iter().map(|r| r["id"].clone()).collect();
    let all = !ids.is_empty() && picked.is_some_and(|p| ids.iter().all(|i| p().contains(i)));
    rsx! {
        div { class: "overflow-x-auto rounded-md border border-slate-200 dark:border-slate-700",
            table { class: "w-full text-left text-sm",
                thead { class: HEAD, tr {
                    if let Some(mut p) = picked { th { class: TH, input { r#type: "checkbox", "aria-label": "Select all", checked: all, onchange: move |_| p.set(if all { vec![] } else { ids.clone() }) } } }
                    for t in ["Roll No.", "Reg. No.", "Name", "Class", "Stream", "Division", "Year", "Gender", "Category"] { th { class: TH, "{t}" } }
                } }
                tbody {
                    for r in rows.iter() {
                        tr { key: "{r[\"id\"]}-{r[\"class\"]}", class: TR,
                            if let Some(mut p) = picked {
                                td { class: TH, input { r#type: "checkbox", "aria-label": "Select {r[\"name\"]}", checked: p().contains(&r["id"]),
                                    onchange: { let id = r["id"].clone(); move |_| { let mut v = p.write(); if let Some(i) = v.iter().position(|x| *x == id) { v.remove(i); } else { v.push(id.clone()); } } } } }
                            }
                            for k in ["rollno", "prn", "name", "class", "admission_faculty", "division", "year", "sex", "category"] { td { class: TH, "{r[k]}" } }
                        }
                    }
                }
            }
        }
        Counts { rows: rows.clone() }
        if rows.is_empty() { div { class: "alert mt-3", "No students match." } }
    }
}

async fn load_current(filter: Row) -> Vec<Row> {
    let mut f = filter;
    f.insert("current".into(), "1".into());
    f.insert("left".into(), "0".into());
    api::get(&format!("/students?{}", api::query(&f))).await.unwrap_or_default()
}

#[component]
pub fn PromotePage(role: Role, toast: Signal<String>) -> Element {
    let filter = use_signal(Row::new);
    let mut picked = use_signal(Vec::<String>::new);
    let mut division = use_signal(String::new);
    let mut stream = use_signal(String::new);
    let mut ask = use_signal(|| None::<&'static str>);
    let divisions = use_resource(|| async { api::list("division").await.unwrap_or_default() });
    let mut rows = use_resource(move || { let f = filter(); async move { load_current(f).await } });
    use_effect(move || { filter(); picked.set(vec![]); });
    let apply = move |_| async move {
        let Some(action) = ask() else { return };
        ask.set(None);
        match api::post_text("/move", &Move { ids: picked(), action: action.into(), division: division(), stream: stream() }).await {
            Ok(m) => { toast.set(format!("✓ {m}")); picked.set(vec![]); rows.restart(); }
            Err(e) => toast.set(e),
        }
    };
    rsx! {
        div { class: "card",
            div { class: "mb-3 grid gap-3 sm:grid-cols-4", ClassFilter { filter } }
            if role != Role::Teacher {
                div { class: "mb-3 flex flex-wrap items-end gap-2",
                    label { class: "label", "New division (optional)"
                        select { class: "input", onchange: move |e| division.set(e.value()),
                            option { value: "", "Keep same" }
                            for d in divisions().unwrap_or_default() { option { value: "{d[\"id\"]}", "{d[\"name\"]}" } }
                        }
                    }
                    label { class: "label", "Stream (10 to 11 only)"
                        select { class: "input", onchange: move |e| stream.set(e.value()),
                            option { value: "", "Choose" }
                            for x in ["SCIENCE", "COMMERCE", "ARTS", "VOCATIONAL"] { option { value: x, "{x}" } }
                        }
                    }
                    button { class: "btn btn-primary", disabled: picked().is_empty(), onclick: move |_| ask.set(Some("promote")), "⬆ Promote" }
                    button { class: "btn", disabled: picked().is_empty(), onclick: move |_| ask.set(Some("retain")), "↻ Repeat class" }
                    button { class: "btn btn-danger", disabled: picked().is_empty(), onclick: move |_| ask.set(Some("demote")), "⬇ Demote" }
                }
            }
            div { class: "alert", "Promote moves to the next class and year. Demote cancels the last promotion. {picked().len()} selected." }
            StudentTable { rows: rows().unwrap_or_default(), picked: Some(picked) }
        }
        if let Some(action) = ask() {
            Modal { title: "Please confirm", onclose: move |_| ask.set(None),
                p { "Apply “{action}” to {picked().len()} student(s)?" }
                div { class: "mt-4 flex justify-end gap-2",
                    button { class: "btn", onclick: move |_| ask.set(None), "Cancel" }
                    button { class: "btn btn-primary", onclick: apply, "Yes, apply" }
                }
            }
        }
    }
}

#[component]
pub fn LcPage(role: Role, toast: Signal<String>) -> Element {
    let filter = use_signal(Row::new);
    let picked = use_signal(Vec::<String>::new);
    let mut form = use_signal(|| LcRequest { progress: "GOOD".into(), conduct: "GOOD".into(), ..Default::default() });
    let mut open = use_signal(|| false);
    let mut preview = use_signal(|| None::<String>);
    let mut remove = use_signal(|| None::<String>);
    let mut search = use_signal(String::new);
    let remarks = use_resource(|| async { api::list("lcremark").await.unwrap_or_default() });
    let mut rows = use_resource(move || { let f = filter(); async move { load_current(f).await } });
    let mut issued = use_resource(|| async { api::get("/lc").await.unwrap_or_default() });
    let mut picked_mut = picked;
    let generate = move |_| async move {
        let mut q = form();
        q.ids = picked();
        match api::post_text("/lc", &q).await {
            Ok(m) => { toast.set(format!("✓ {m}")); open.set(false); picked_mut.set(vec![]); rows.restart(); issued.restart(); }
            Err(e) => toast.set(e),
        }
    };
    let needle = search().to_lowercase();
    let list: Vec<Row> = issued().unwrap_or_default().into_iter().filter(|r| needle.is_empty() || r.values().any(|v| v.to_lowercase().contains(&needle))).collect();
    rsx! {
        if role != Role::Teacher {
            div { class: "card",
                h3 { class: "mb-3 text-lg font-semibold", "Generate leaving certificate" }
                div { class: "mb-3 grid gap-3 sm:grid-cols-4", ClassFilter { filter } }
                button { class: "btn btn-primary mb-3", disabled: picked().is_empty(), onclick: move |_| open.set(true), "Generate LC ({picked().len()})" }
                StudentTable { rows: rows().unwrap_or_default(), picked: Some(picked) }
            }
        }
        div { class: "card",
            h3 { class: "mb-3 text-lg font-semibold", "Issued certificates" }
            input { class: "input mb-3 sm:w-72", r#type: "search", placeholder: "Search…", value: "{search}", oninput: move |e| search.set(e.value()) }
            div { class: "overflow-x-auto rounded-md border border-slate-200 dark:border-slate-700",
                table { class: "w-full text-left text-sm",
                    thead { class: HEAD, tr { for t in ["Sr. No.", "Reg. No.", "Name", "Left on", "Prints", "Actions"] { th { class: TH, "{t}" } } } }
                    tbody {
                        for r in list.iter().cloned() {
                            tr { key: "{r[\"id\"]}", class: TR,
                                for k in ["sr", "prn", "name", "leaving"] { td { class: TH, "{r[k]}" } }
                                td { class: TH, "{r[\"printed\"]} original, {r[\"duplicates\"]} duplicate" }
                                td { class: "px-3 py-2 whitespace-nowrap",
                                    button { class: "btn btn-sm mr-1", onclick: { let id = r["id"].clone(); move |_| preview.set(Some(id.clone())) }, "View" }
                                    if role != Role::Teacher {
                                        button { class: "btn btn-sm btn-primary mr-1", onclick: { let id = r["id"].clone(); move |_| { let id = id.clone(); async move {
                                            match api::post(&format!("/lc/{id}/print"), &()).await {
                                                Ok(()) => { preview.set(Some(id)); issued.restart(); }
                                                Err(e) => toast.set(e),
                                            }
                                        } } }, "Issue print" }
                                    }
                                    if role == Role::Admin {
                                        button { class: "btn btn-sm mr-1", onclick: { let id = r["id"].clone(); move |_| { let id = id.clone(); async move {
                                            match api::post(&format!("/lc/{id}/reset"), &()).await { Ok(()) => { toast.set("✓ Print count reset".into()); issued.restart(); } Err(e) => toast.set(e) }
                                        } } }, "Reset prints" }
                                        button { class: "btn btn-sm btn-danger", onclick: { let id = r["id"].clone(); move |_| remove.set(Some(id.clone())) }, "Delete" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if list.is_empty() { div { class: "alert mt-3", "No certificates yet." } }
        }
        if open() {
            Modal { title: "Leaving certificate details", onclose: move |_| open.set(false),
                div { class: "grid gap-3 sm:grid-cols-2",
                    div { class: "label", "Date of leaving *" DateInput { value: form().leaving, onchange: move |v| form.write().leaving = v } }
                    div { class: "label", "Date of issue" DateInput { value: form().issue, onchange: move |v| form.write().issue = v } }
                    label { class: "label", "Progress *" input { class: "input", value: "{form().progress}", oninput: move |e| form.write().progress = e.value() } }
                    label { class: "label", "Conduct *" input { class: "input", value: "{form().conduct}", oninput: move |e| form.write().conduct = e.value() } }
                    label { class: "label", "Reason of leaving *" input { class: "input", value: "{form().reason}", oninput: move |e| form.write().reason = e.value() } }
                    label { class: "label", "Studying in class and since when *" input { class: "input", value: "{form().studying}", oninput: move |e| form.write().studying = e.value() } }
                    label { class: "label", "Remarks"
                        select { class: "input", onchange: move |e| form.write().remarks = e.value(),
                            option { value: "", "None" }
                            for m in remarks().unwrap_or_default() { option { value: "{m[\"name\"]}", selected: form().remarks == m["name"], "{m[\"name\"]}" } }
                        }
                    }
                }
                div { class: "mt-4 flex justify-end", button { class: "btn btn-primary", onclick: generate, "Generate for {picked().len()} student(s)" } }
            }
        }
        if let Some(id) = preview() {
            Modal { title: "Leaving certificate", onclose: move |_| preview.set(None),
                iframe { id: "lcframe", title: "Certificate", class: "h-[65vh] w-full rounded border bg-white", src: api::url(&format!("/lc/{id}")) }
                if role != Role::Teacher {
                    div { class: "mt-3 flex justify-end", button { class: "btn btn-primary", onclick: move |_| { document::eval("document.getElementById('lcframe').contentWindow.print()"); }, "🖨 Print" } }
                }
            }
        }
        if let Some(id) = remove() {
            Modal { title: "Delete certificate", onclose: move |_| remove.set(None),
                p { "Delete this certificate? The student becomes active again." }
                div { class: "mt-4 flex justify-end gap-2",
                    button { class: "btn", onclick: move |_| remove.set(None), "Cancel" }
                    button { class: "btn btn-danger", onclick: move |_| { let id = id.clone(); async move {
                        remove.set(None);
                        match api::delete(&format!("/lc/{id}")).await { Ok(()) => { toast.set("✓ Deleted".into()); rows.restart(); issued.restart(); } Err(e) => toast.set(e) }
                    } }, "Delete" }
                }
            }
        }
    }
}

#[component]
pub fn ReportPage() -> Element {
    let filter = use_signal(Row::new);
    let rows = use_resource(move || { let f = filter(); async move { api::get(&format!("/students?{}", api::query(&f))).await.unwrap_or_default() } });
    let lists = use_resource(|| async {
        let mut out = Vec::new();
        for k in ["religion", "category", "caste", "subcaste"] { out.push(api::list(k).await.unwrap_or_default().iter().map(|r| r["name"].clone()).collect::<Vec<_>>()); }
        out
    });
    let lists = lists().unwrap_or_default();
    let found = rows().unwrap_or_default();
    let yes_no = vec!["YES".to_string(), "NO".to_string()];
    let count = |class: &str, category: &str, sex: &str| found.iter().filter(|r| r["class"] == class && r["category"] == category && r["sex"] == sex).count();
    let mut categories: Vec<String> = found.iter().map(|r| r["category"].clone()).collect();
    categories.sort(); categories.dedup();
    rsx! {
        div { class: "card",
            h3 { class: "mb-3 text-lg font-semibold", "Filters" }
            div { class: "grid gap-3 sm:grid-cols-3 lg:grid-cols-4",
                ClassFilter { filter }
                Pick { label: "Admission year", name: "admyear", options: { let mut y: Vec<String> = found.iter().map(|r| r["admyear"].clone()).collect(); y.sort(); y.dedup(); y }, filter }
                Pick { label: "Gender", name: "sex", options: vec!["MALE".into(), "FEMALE".into(), "OTHER".into()], filter }
                for (i, (label, name)) in [("Religion", "religion"), ("Category", "category"), ("Caste", "caste"), ("Sub-caste", "subcaste")].into_iter().enumerate() {
                    Pick { key: "{name}", label, name, options: lists.get(i).cloned().unwrap_or_default(), filter }
                }
                Pick { label: "BPL", name: "bpl", options: yes_no.clone(), filter }
                Pick { label: "Disability", name: "pwd", options: yes_no.clone(), filter }
                Pick { label: "Minority", name: "minority", options: yes_no.clone(), filter }
            }
        }
        div { class: "card",
            h3 { class: "mb-3 text-lg font-semibold", "Category summary (boys / girls)" }
            div { class: "overflow-x-auto",
                table { class: "w-full text-left text-sm",
                    thead { class: HEAD, tr { th { class: TH, "Category" } for c in 1..=12 { th { class: TH, "Class {c}" } } } }
                    tbody { for cat in categories {
                        tr { key: "{cat}", class: TR,
                            td { class: TH, if cat.is_empty() { "Not set" } else { "{cat}" } }
                            for c in (1..=12).map(|c| c.to_string()) { td { class: "px-3 py-2 whitespace-nowrap", "{count(&c, &cat, \"MALE\")} / {count(&c, &cat, \"FEMALE\")}" } }
                        }
                    } }
                }
            }
        }
        div { class: "card",
            div { class: "mb-3 flex flex-wrap items-center justify-between gap-2",
                h3 { class: "text-lg font-semibold", "Students ({found.len()} class records)" }
                a { class: "btn ml-auto", href: api::url(&format!("/classlist?{}", api::query(&filter()))), target: "_blank", "🖨 Printable list" }
                a { class: "btn", href: api::url(&format!("/report?{}", api::query(&filter()))), download: "report.xlsx", "⬇ Export Excel" }
            }
            StudentTable { rows: found.clone(), picked: None }
        }
    }
}

#[component]
pub fn BonafidePage(role: Role, toast: Signal<String>) -> Element {
    let filter = use_signal(Row::new);
    let mut picked = use_signal(Vec::<String>::new);
    let mut issue = use_signal(String::new);
    let mut purpose = use_signal(String::new);
    let mut preview = use_signal(|| None::<String>);
    let rows = use_resource(move || { let f = filter(); async move { api::get(&format!("/students?{}", api::query(&f))).await.unwrap_or_default() } });
    let mut issued = use_resource(|| async { api::get("/bonafide").await.unwrap_or_default() });
    use_effect(move || { filter(); picked.set(vec![]); });
    let generate = move |_| async move {
        // Without a class filter, a selected student gets the latest class.
        let found = rows().unwrap_or_default();
        let students = picked().into_iter().filter_map(|id| found.iter().filter(|r| r["id"] == id).max_by_key(|r| r["class"].parse::<u8>().unwrap_or(0)).map(|r| ClassRef { id, class: r["class"].clone() })).collect();
        match api::post_text("/bonafide", &BonafideRequest { students, issue: issue(), purpose: purpose() }).await {
            Ok(m) => { toast.set(format!("✓ {m}")); picked.set(vec![]); issued.restart(); }
            Err(e) => toast.set(e),
        }
    };
    // One table row per student.
    let mut latest = rows().unwrap_or_default();
    latest.retain(|r| r["current"] == "1" || !filter().values().all(|v| v.is_empty()));
    latest.dedup_by(|a, b| a["id"] == b["id"]);
    rsx! {
        if role != Role::Teacher {
            div { class: "card",
                h3 { class: "mb-3 text-lg font-semibold", "Generate bonafide certificate" }
                div { class: "mb-3 grid gap-3 sm:grid-cols-4", ClassFilter { filter } }
                div { class: "mb-3 grid gap-3 sm:grid-cols-2",
                    div { class: "label", "Date of issue *" DateInput { value: issue(), onchange: move |v| issue.set(v) } }
                    label { class: "label", "Purpose (optional)" input { class: "input", maxlength: "100", value: "{purpose}", oninput: move |e| purpose.set(e.value()) } }
                }
                button { class: "btn btn-primary mb-3", disabled: picked().is_empty(), onclick: generate, "Generate ({picked().len()})" }
                StudentTable { rows: latest, picked: Some(picked) }
            }
        }
        div { class: "card",
            h3 { class: "mb-3 text-lg font-semibold", "Issued bonafide certificates" }
            div { class: "overflow-x-auto rounded-md border border-slate-200 dark:border-slate-700",
                table { class: "w-full text-left text-sm",
                    thead { class: HEAD, tr { for t in ["No.", "Reg. No.", "Name", "Class", "Issued", "Actions"] { th { class: TH, "{t}" } } } }
                    tbody { for r in issued().unwrap_or_default() {
                        tr { key: "{r[\"number\"]}", class: TR,
                            for k in ["number", "prn", "name", "class", "issue"] { td { class: TH, "{r[k]}" } }
                            td { class: "px-3 py-2 whitespace-nowrap",
                                button { class: "btn btn-sm mr-1", onclick: { let n = r["number"].clone(); move |_| preview.set(Some(n.clone())) }, "View / Print" }
                                if role == Role::Admin {
                                    button { class: "btn btn-sm btn-danger", onclick: { let n = r["number"].clone(); move |_| { let n = n.clone(); async move {
                                        if !document::eval("return confirm('Delete this certificate?')").join::<bool>().await.unwrap_or(false) { return; }
                                        match api::delete(&format!("/bonafide/{n}")).await { Ok(()) => { toast.set("✓ Deleted".into()); issued.restart(); } Err(e) => toast.set(e) }
                                    } } }, "Delete" }
                                }
                            }
                        }
                    } }
                }
            }
        }
        if let Some(n) = preview() {
            Modal { title: "Bonafide certificate", onclose: move |_| preview.set(None),
                PrintFrame { src: api::url(&format!("/bonafide/{n}")) }
            }
        }
    }
}

#[component]
fn PrintFrame(src: String) -> Element {
    rsx! {
        iframe { id: "printframe", title: "Print preview", class: "h-[65vh] w-full rounded border bg-white", src: "{src}" }
        div { class: "mt-3 flex justify-end", button { class: "btn btn-primary", onclick: move |_| { document::eval("document.getElementById('printframe').contentWindow.print()"); }, "🖨 Print" } }
    }
}

#[component]
pub fn IdCardPage() -> Element {
    let filter = use_signal(Row::new);
    let mut staff = use_signal(|| false);
    let src = if staff() { api::url("/idcards?type=staff") } else { api::url(&format!("/idcards?{}", api::query(&filter()))) };
    rsx! {
        div { class: "card",
            div { class: "mb-3 flex gap-2",
                button { class: if !staff() { "btn btn-primary" } else { "btn" }, onclick: move |_| staff.set(false), "Students" }
                button { class: if staff() { "btn btn-primary" } else { "btn" }, onclick: move |_| staff.set(true), "Staff" }
            }
            if !staff() { div { class: "mb-3 grid gap-3 sm:grid-cols-4", ClassFilter { filter } } }
            PrintFrame { key: "{src}", src: src.clone() }
        }
    }
}

#[component]
pub fn Counts(rows: Vec<Row>) -> Element {
    let count = |sex: Option<&str>| rows.iter().filter(|r| sex.is_none_or(|s| r.get("sex").map(String::as_str) == Some(s))).map(|r| r.get("prn").unwrap_or(&r["id"]).clone()).collect::<std::collections::HashSet<_>>().len();
    rsx! {
        div { class: "mt-3 flex flex-wrap gap-2 text-sm font-semibold",
            span { class: "rounded-md bg-blue-600 px-3 py-1 text-white", "Boys: {count(Some(\"MALE\"))}" }
            span { class: "rounded-md bg-rose-700 px-3 py-1 text-white", "Girls: {count(Some(\"FEMALE\"))}" }
            if count(Some("OTHER")) > 0 { span { class: "rounded-md bg-amber-700 px-3 py-1 text-white", "Other: {count(Some(\"OTHER\"))}" } }
            span { class: "rounded-md bg-slate-700 px-3 py-1 text-white", "Total: {count(None)}" }
        }
    }
}

#[component]
pub fn RollNoPage(role: Role, toast: Signal<String>) -> Element {
    let filter = use_signal(Row::new);
    let mut typed = use_signal(Row::new);
    let mut order = use_signal(|| "surname".to_string());
    let chosen = move || ["year", "class"].iter().all(|k| filter().get(*k).is_some_and(|v| !v.is_empty()));
    let mut rows = use_resource(move || { let mut f = filter(); async move {
        f.insert("left".into(), "0".into());
        if ["year", "class"].iter().any(|k| f.get(*k).is_none_or(|v| v.is_empty())) { return Vec::new(); }
        api::get(&format!("/students?{}", api::query(&f))).await.unwrap_or_default()
    } });
    use_effect(move || { filter(); typed.set(Row::new()); });
    let auto = move |_| {
        let mut list = rows().unwrap_or_default();
        let first = match order().as_str() { "girls" => "FEMALE", "boys" => "MALE", _ => "" };
        // "name" is surname, first name, father name, so this is ascending surname order.
        list.sort_by_key(|r| (r["division"].clone(), !first.is_empty() && r["sex"] != first, r["name"].to_lowercase()));
        let (mut division, mut n) = (String::new(), 0);
        let mut out = Row::new();
        for r in list {
            if r["division"] != division { division = r["division"].clone(); n = 0; }
            n += 1;
            out.insert(r["id"].clone(), n.to_string());
        }
        typed.set(out);
        toast.set("✓ Numbers filled in. Press Save to keep them.".into());
    };
    let save = move |_| async move {
        let items: Vec<RollNo> = rows().unwrap_or_default().iter().filter_map(|r| typed().get(&r["id"]).map(|n| RollNo { id: r["id"].clone(), class: r["class"].clone(), rollno: n.trim().to_string() })).collect();
        match api::post_text("/rollno", &items).await {
            Ok(m) => { toast.set(format!("✓ {m}")); typed.set(Row::new()); rows.restart(); }
            Err(e) => toast.set(e),
        }
    };
    let list = rows().unwrap_or_default();
    rsx! {
        div { class: "card",
            div { class: "mb-3 grid gap-3 sm:grid-cols-4", ClassFilter { filter } }
            if !chosen() { div { class: "alert", "Choose the academic year and class first." } }
            else {
                if role != Role::Teacher {
                    div { class: "mb-3 flex flex-wrap items-end gap-2",
                        label { class: "label", "Order"
                            select { class: "input", onchange: move |e| order.set(e.value()),
                                option { value: "surname", "Surname A to Z" } option { value: "girls", "Girls first, then surname" } option { value: "boys", "Boys first, then surname" }
                            }
                        }
                        button { class: "btn", onclick: auto, "Auto assign roll numbers" }
                        button { class: "btn btn-primary", disabled: typed().is_empty(), onclick: save, "Save roll numbers" }
                    }
                }
                div { class: "overflow-x-auto rounded-md border border-slate-200 dark:border-slate-700",
                    table { class: "w-full text-left text-sm",
                        thead { class: HEAD, tr { for t in ["Roll No.", "Name", "Division", "Gender"] { th { class: TH, "{t}" } } } }
                        tbody { for r in list.iter().cloned() {
                            tr { key: "{r[\"id\"]}", class: TR,
                                td { class: TH, input { class: "input w-20", inputmode: "numeric", maxlength: "6", disabled: role == Role::Teacher, "aria-label": "Roll number of {r[\"name\"]}",
                                    value: typed().get(&r["id"]).cloned().unwrap_or(r["rollno"].clone()),
                                    oninput: { let id = r["id"].clone(); move |e: FormEvent| { typed.write().insert(id.clone(), e.value()); } } } }
                                for k in ["name", "division", "sex"] { td { class: TH, "{r[k]}" } }
                            }
                        } }
                    }
                }
                Counts { rows: list.clone() }
            }
        }
    }
}

#[component]
pub fn AttendancePage(toast: Signal<String>) -> Element {
    let mut filter = use_signal(Row::new);
    let mut absent = use_signal(Vec::<String>::new);
    let ready = move |key: &str| filter().get("class").is_some_and(|v| !v.is_empty()) && filter().get(key).is_some_and(|v| !v.is_empty());
    let mut rows = use_resource(move || { let f = filter(); async move {
        if ["class", "date"].iter().any(|k| f.get(*k).is_none_or(|v| v.is_empty())) { return Vec::new(); }
        let found = api::get(&format!("/attendance?{}", api::query(&f))).await.unwrap_or_default();
        absent.set(found.iter().filter(|r| r["present"] == "0").map(|r| r["id"].clone()).collect());
        found
    } });
    let divisions = use_resource(|| async { api::list("division").await.unwrap_or_default().iter().map(|r| r["name"].clone()).collect::<Vec<_>>() });
    let list = rows().unwrap_or_default();
    let present: Vec<Row> = list.iter().filter(|r| !absent().contains(&r["id"])).cloned().collect();
    let saved = !list.is_empty() && list.iter().all(|r| !r["present"].is_empty());
    let save = move |_| async move {
        let marks = rows().unwrap_or_default().iter().map(|r| Mark { id: r["id"].clone(), present: !absent().contains(&r["id"]) }).collect();
        let request = Attendance { date: filter().get("date").cloned().unwrap_or_default(), class: filter().get("class").cloned().unwrap_or_default(), marks };
        match api::post_text("/attendance", &request).await {
            Ok(m) => { toast.set(format!("✓ {m}")); rows.restart(); }
            Err(e) => toast.set(e),
        }
    };
    rsx! {
        div { class: "card",
            div { class: "mb-3 grid gap-3 sm:grid-cols-5",
                div { class: "label", "Date" DateInput { value: "", onchange: move |v: String| { filter.write().insert("date".into(), to_iso(&v).unwrap_or_default()); } } }
                Pick { label: "Class", name: "class", options: (1..=12).map(|c| c.to_string()).collect(), filter }
                Pick { label: "Stream", name: "admission_faculty", options: ["SCIENCE", "COMMERCE", "ARTS", "VOCATIONAL"].map(String::from).to_vec(), filter }
                Pick { label: "Division", name: "division", options: divisions().unwrap_or_default(), filter }
                div { class: "label", "Register month (MM-YYYY)"
                    MonthInput { onchange: move |v| { filter.write().insert("month".into(), v); } }
                }
            }
            if ready("month") {
                div { class: "mb-3 flex gap-2",
                    a { class: "btn", href: api::url(&format!("/register?{}", api::query(&filter()))), target: "_blank", "🖨 Monthly register" }
                    a { class: "btn", href: api::url(&format!("/register.xlsx?{}", api::query(&filter()))), download: "attendance.xlsx", "⬇ Export Excel" }
                }
            }
            if !ready("date") { div { class: "alert", "Choose a date and class to mark attendance." } }
            else {
                div { class: "alert", if saved { "Attendance is saved for this date. Change it and save again if needed." } else { "Not saved yet. Everyone is marked present; untick the absent students." } }
                div { class: "overflow-x-auto rounded-md border border-slate-200 dark:border-slate-700",
                    table { class: "w-full text-left text-sm",
                        thead { class: HEAD, tr { for t in ["Present", "Roll No.", "Name", "Gender"] { th { class: TH, "{t}" } } } }
                        tbody { for r in list.iter().cloned() {
                            tr { key: "{r[\"id\"]}", class: TR,
                                td { class: TH, input { class: "h-5 w-5", r#type: "checkbox", "aria-label": "Present: {r[\"name\"]}", checked: !absent().contains(&r["id"]),
                                    onchange: { let id = r["id"].clone(); move |_| { let mut a = absent.write(); if let Some(i) = a.iter().position(|x| *x == id) { a.remove(i); } else { a.push(id.clone()); } } } } }
                                for k in ["rollno", "name", "sex"] { td { class: TH, "{r[k]}" } }
                            }
                        } }
                    }
                }
                p { class: "mt-3 text-sm font-semibold", "Present:" }
                Counts { rows: present }
                p { class: "mt-2 text-sm", "Absent: {absent().len()}" }
                button { class: "btn btn-primary mt-3", disabled: list.is_empty(), onclick: save, "Save attendance" }
            }
        }
    }
}

#[component]
pub fn ScholarshipPage(role: Role, toast: Signal<String>) -> Element {
    let filter = use_signal(Row::new);
    let mut picked = use_signal(Vec::<String>::new);
    let mut remove = use_signal(|| None::<String>);
    let mut scheme = use_signal(String::new);
    let schemes = use_resource(|| async { api::list("scheme").await.unwrap_or_default() });
    let query = move || { let mut f = filter(); f.insert("scheme".into(), scheme()); f };
    let ready = move || !scheme().is_empty() && filter().get("year").is_some_and(|y| !y.is_empty());
    let rows = use_resource(move || { let q = query(); let ok = ready(); async move { if !ok { return Vec::new(); } api::get(&format!("/eligible?{}", api::query(&q))).await.unwrap_or_default() } });
    let mut given = use_resource(move || { let q = query(); async move { api::get(&format!("/awards?{}", api::query(&q))).await.unwrap_or_default() } });
    use_effect(move || { filter(); scheme(); picked.set(vec![]); });
    let add = move |_| async move {
        let a = Award { scheme: scheme(), year: filter().get("year").cloned().unwrap_or_default(), students: picked() };
        match api::post_text("/awards", &a).await {
            Ok(m) => { toast.set(format!("✓ {m}")); picked.set(vec![]); given.restart(); }
            Err(e) => toast.set(e),
        }
    };
    let list = given().unwrap_or_default();
    let sum: u64 = list.iter().filter_map(|r| r["total"].parse::<u64>().ok()).sum();
    rsx! {
        div { class: "card",
            div { class: "mb-3 grid gap-3 sm:grid-cols-4",
                label { class: "label", "Scholarship"
                    select { class: "input", onchange: move |e| scheme.set(e.value()),
                        option { value: "", "All / choose" }
                        for s in schemes().unwrap_or_default() { option { value: "{s[\"id\"]}", "{s[\"name\"]}" } }
                    }
                }
                ClassFilter { filter }
            }
            if !ready() { div { class: "alert", "Choose a scholarship and academic year to see eligible students. Add schemes under Scholarship Schemes." } }
            else if role != Role::Teacher {
                button { class: "btn btn-primary mb-3", disabled: picked().is_empty(), onclick: add, "Give scholarship ({picked().len()})" }
                StudentTable { rows: rows().unwrap_or_default().into_iter().filter(|r| ["class", "division", "admission_faculty"].iter().all(|k| filter().get(*k).is_none_or(|v| v.is_empty() || &r[*k] == v))).collect::<Vec<_>>(), picked: Some(picked) }
            }
        }
        div { class: "card",
            div { class: "mb-3 flex flex-wrap items-center justify-between gap-2",
                h3 { class: "text-lg font-semibold", "Scholarships given — total ₹{sum}" }
                a { class: "btn", href: api::url(&format!("/awards.xlsx?{}", api::query(&query()))), download: "scholarships.xlsx", "⬇ Export Excel" }
            }
            div { class: "overflow-x-auto rounded-md border border-slate-200 dark:border-slate-700",
                table { class: "w-full text-left text-sm",
                    thead { class: HEAD, tr { for t in ["Scholarship", "Year", "Class", "Reg. No.", "Name", "Amount", "Months", "Total", ""] { th { class: TH, "{t}" } } } }
                    tbody { for r in list.iter().cloned() {
                        tr { key: "{r[\"id\"]}", class: TR,
                            for k in ["scholarship", "year", "class", "prn", "name", "amount", "months", "total"] { td { class: TH, "{r[k]}" } }
                            td { class: TH, if role == Role::Admin { button { class: "btn btn-sm btn-danger", onclick: { let id = r["id"].clone(); move |_| remove.set(Some(id.clone())) }, "Delete" } } }
                        }
                    } }
                }
            }
            Counts { rows: list.clone() }
        }
        if let Some(id) = remove() {
            Modal { title: "Delete scholarship entry", onclose: move |_| remove.set(None),
                p { "Delete this entry? This cannot be undone." }
                div { class: "mt-4 flex justify-end gap-2",
                    button { class: "btn", onclick: move |_| remove.set(None), "Cancel" }
                    button { class: "btn btn-danger", onclick: move |_| { let id = id.clone(); async move {
                        remove.set(None);
                        match api::delete(&format!("/awards/{id}")).await { Ok(()) => { toast.set("✓ Deleted".into()); given.restart(); } Err(e) => toast.set(e) }
                    } }, "Delete" }
                }
            }
        }
    }
}

#[component]
pub fn ActivityPage() -> Element {
    let rows = use_resource(|| async { api::get("/activity").await.unwrap_or_default() });
    let mut search = use_signal(String::new);
    let needle = search().to_lowercase();
    let list: Vec<Row> = rows().unwrap_or_default().into_iter().filter(|r| needle.is_empty() || r.values().any(|v| v.to_lowercase().contains(&needle))).collect();
    rsx! {
        div { class: "card",
            input { class: "input mb-3 sm:w-72", r#type: "search", placeholder: "Search user, action or date…", value: "{search}", oninput: move |e| search.set(e.value()) }
            div { class: "overflow-x-auto rounded-md border border-slate-200 dark:border-slate-700",
                table { class: "w-full text-left text-sm",
                    thead { class: HEAD, tr { for t in ["Date and time", "User", "Action"] { th { class: TH, "{t}" } } } }
                    tbody { for r in list.iter().take(200) {
                        tr { key: "{r[\"id\"]}", class: TR,
                            td { class: "px-3 py-2 whitespace-nowrap", "{r[\"at\"]}" }
                            td { class: TH, "{r[\"username\"]}" }
                            td { class: TH, "{r[\"action\"]}" }
                        }
                    } }
                }
            }
            if list.is_empty() { div { class: "alert mt-3", "Nothing recorded yet." } }
        }
    }
}
