use dioxus::prelude::*;
use gloo_net::http::Request;
use shared::*;
use crate::{api, widgets::{DateInput, Modal}};

const PER_STEP: usize = 6;

/// Small counters, one per setup list.
#[component]
pub fn Dashboard(page: Signal<&'static str>) -> Element {
    let counts = use_resource(|| async {
        let mut out = Vec::new();
        for m in MASTERS.iter().filter(|m| !m.single) {
            out.push((m.key, m.title, api::list(m.key).await.map(|r| r.len()).ok()));
        }
        out
    });
    const COLORS: [&str; 4] = ["bg-blue-600", "bg-green-700", "bg-amber-700", "bg-rose-700"];
    rsx! {
        div { class: "grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-4",
            for (i, (key, title, n)) in counts().unwrap_or_default().into_iter().enumerate() {
                button { key: "{key}", class: "rounded-lg p-4 text-left text-white shadow transition hover:-translate-y-0.5 hover:shadow-lg {COLORS[i % 4]}",
                    onclick: move |_| page.set(key),
                    b { class: "block text-3xl", {n.map(|n| n.to_string()).unwrap_or("-".into())} }
                    "{title}"
                }
            }
        }
    }
}

const PAGE_SIZE: usize = 10;

fn view_label(staff: bool) -> &'static str { if staff { "Photo" } else { "View" } }

type Lookup = std::collections::BTreeMap<String, Vec<Row>>;

fn shown(f: &Field, v: &str, lookup: &Lookup) -> String {
    match f.input.strip_prefix("ref:") {
        Some(k) => lookup.get(k).and_then(|l| l.iter().find(|c| c["id"] == v)).map(|c| c["name"].clone()).unwrap_or_default(),
        None if f.input == "date" => show_date(v),
        None => v.to_string(),
    }
}

#[component]
fn RecordForm(kind: Master, form: Signal<Row>, lookup: Signal<Lookup>, toast: Signal<String>, save: EventHandler<()>) -> Element {
    let mut step = use_signal(|| 0usize);
    let fields: Vec<Field> = kind.fields.iter().copied().filter(|f| f.input != "auto").collect();
    let per = if fields.len() > 20 { 8 } else { PER_STEP };
    let steps = fields.len().div_ceil(per);
    let part: Vec<Field> = fields.iter().copied().skip(step() * per).take(per).collect();
    let checked = part.clone();
    let next = move |_| {
        for f in &checked {
            let v = form().get(f.name).cloned().unwrap_or_default();
            if let Err(e) = check_field(f, v.trim()) { return toast.set(e); }
        }
        step += 1;
    };
    rsx! {
        if steps > 1 {
            div { class: "mb-4 flex gap-2",
                for i in 0..steps { span { key: "{i}", class: if i <= step() { "flex-1 border-b-4 border-blue-600 pb-1 text-center text-sm font-semibold" } else { "flex-1 border-b-4 border-slate-300 pb-1 text-center text-sm text-slate-500 dark:border-slate-600" }, "Step {i + 1}" } }
            }
        }
        div { class: "grid gap-3 sm:grid-cols-2",
            for f in part {
                div { key: "{f.name}", class: "label", "{f.label}" if f.required { span { class: "text-red-600", " *" } }
                    if let Some(k) = f.input.strip_prefix("ref:") {
                        select { class: "input", onchange: move |e| { form.write().insert(f.name.into(), e.value()); },
                            option { value: "", selected: form().get(f.name).is_none_or(|v| v.is_empty()), "Select" }
                            for c in lookup().get(k).cloned().unwrap_or_default() { option { value: "{c[\"id\"]}", selected: form().get(f.name) == Some(&c["id"]), "{c[\"name\"]}" } }
                        }
                    } else if let Some(options) = f.input.strip_prefix("select:") {
                        select { class: "input", onchange: move |e| { form.write().insert(f.name.into(), e.value()); },
                            option { value: "", selected: form().get(f.name).is_none_or(|v| v.is_empty()), "Select" }
                            for o in options.split('|') { option { value: o, selected: form().get(f.name).map(String::as_str) == Some(o), "{o}" } }
                        }
                    } else if f.input == "date" {
                        DateInput { value: form().get(f.name).cloned().unwrap_or_default(), onchange: move |v| { form.write().insert(f.name.into(), v); } }
                    } else if f.input == "textarea" {
                        textarea { class: "input", maxlength: "{f.max}", value: form().get(f.name).cloned().unwrap_or_default(), oninput: move |e| { form.write().insert(f.name.into(), e.value()); } }
                    } else {
                        input { class: "input", r#type: if f.input == "digits" { "text" } else { f.input }, maxlength: "{f.max}", value: form().get(f.name).cloned().unwrap_or_default(),
                            oninput: move |e| { form.write().insert(f.name.into(), e.value()); } }
                    }
                }
            }
        }
        div { class: "mt-4 flex flex-wrap justify-end gap-2",
            if steps > 1 { button { class: "btn", disabled: step() == 0, onclick: move |_| step -= 1, "← Previous" } }
            if step() + 1 < steps { button { class: "btn btn-primary", onclick: next, "Next →" } }
            else { button { class: "btn btn-primary", onclick: move |_| save.call(()), "Save" } }
        }
    }
}

#[component]
pub fn MasterPage(kind: Master, role: Role, toast: Signal<String>) -> Element {
    let mut rows = use_signal(Vec::<Row>::new);
    let mut lookup = use_signal(Lookup::new);
    let mut view = use_signal(|| None::<Row>);
    let mut year = use_signal(String::new);
    let mut form = use_signal(Row::new);
    let mut editing = use_signal(|| None::<String>);
    let mut modal = use_signal(|| false);
    let mut confirm = use_signal(|| None::<Row>);
    let mut search = use_signal(String::new);
    let mut page = use_signal(|| 0usize);
    let key = kind.key;
    let reload = move || async move {
        match api::list(key).await {
            Ok(r) => rows.set(r),
            Err(e) => toast.set(e),
        }
    };
    use_future(move || async move {
        for k in kind.fields.iter().filter_map(|f| f.input.strip_prefix("ref:")) {
            let l = api::list(k).await.unwrap_or_default();
            lookup.write().insert(k.to_string(), l);
        }
        reload().await;
    });
    let can_write = role != Role::Teacher;
    let save = move |_| async move {
        let row = match validate(&kind, &form()) { Ok(r) => r, Err(e) => return toast.set(e) };
        let result = match editing() {
            Some(id) => api::send(Request::put(&api::url(&format!("/m/{key}/{id}"))), &row).await,
            None => api::post(&format!("/m/{key}"), &row).await,
        };
        match result {
            Ok(()) => { toast.set("✓ Saved".into()); modal.set(false); reload().await; }
            Err(e) => toast.set(e),
        }
    };
    let remove = move |_| async move {
        let Some(row) = confirm() else { return };
        confirm.set(None);
        match api::delete(&format!("/m/{key}/{}", row["id"])).await {
            Ok(()) => { toast.set("✓ Deleted".into()); reload().await; }
            Err(e) => toast.set(e),
        }
    };
    let mut open_form = move |row: Option<Row>| {
        editing.set(row.as_ref().map(|r| r["id"].clone()));
        form.set(row.unwrap_or_default());
        modal.set(true);
    };
    let needle = search().to_lowercase();
    let cats = lookup();
    let student = kind.key == "primary";
    let staff = kind.key == "staff";
    let columns: Vec<Field> = kind.fields.iter().copied().filter(|f| kind.list.is_empty() || kind.list.contains(&f.name)).collect();
    let mut years: Vec<String> = rows().iter().filter_map(|r| r.get("admyear").cloned()).collect();
    years.sort(); years.dedup();
    let found: Vec<Row> = rows().into_iter().filter(|r| year().is_empty() || r.get("admyear") == Some(&year()))
        .filter(|r| needle.is_empty() || kind.fields.iter().any(|f| shown(f, &r[f.name], &cats).to_lowercase().contains(&needle))).collect();
    let pages = found.len().div_ceil(PAGE_SIZE).max(1);
    let current = page().min(pages - 1);
    let total = found.len();
    let everyone = found.clone();
    let visible: Vec<(usize, Row)> = found.into_iter().enumerate().skip(current * PAGE_SIZE).take(PAGE_SIZE).collect();
    let first = rows().first().cloned();

    rsx! {
        if !can_write { div { class: "alert", "You can view and export these records, but not change them." } }
        div { class: "card",
            div { class: "mb-3 flex flex-wrap items-center gap-2",
                if can_write {
                    if kind.single {
                        button { class: "btn btn-primary", onclick: { let first = first.clone(); move |_| open_form(first.clone()) }, "✎ Edit details" }
                    } else {
                        button { class: "btn btn-primary", onclick: move |_| open_form(None), "+ Add new" }
                    }
                }
                a { class: "btn", href: api::url(&format!("/export/{key}?year={year}")), download: "{key}.xlsx", "⬇ Export Excel" }
                if student {
                    select { class: "input sm:w-40", "aria-label": "Admission year", onchange: move |e| { year.set(e.value()); page.set(0); },
                        option { value: "", "All years" }
                        for y in years { option { value: "{y}", "{y}" } }
                    }
                }
                if !kind.single {
                    input { class: "input sm:ml-auto sm:w-64", r#type: "search", placeholder: "Search…", value: "{search}", oninput: move |e| { search.set(e.value()); page.set(0); } }
                }
            }
            if kind.import && can_write {
                label { class: "label mb-3", "Import Excel (first row = column headings)"
                    input { class: "input", r#type: "file", accept: ".xls,.xlsx", onchange: move |e| async move {
                        let Some(file) = e.files().into_iter().next() else { return };
                        match file.read_bytes().await {
                            Ok(bytes) => match api::upload(&format!("/import/{key}"), &bytes).await {
                                Ok(m) => { toast.set(format!("✓ {m}")); reload().await; }
                                Err(m) => toast.set(m),
                            },
                            Err(err) => toast.set(err.to_string()),
                        }
                    } }
                }
            }
            if kind.key == "school" && can_write {
                label { class: "label mb-3", "School logo (JPG or PNG, up to 200 KB)"
                    input { class: "input", r#type: "file", accept: ".jpg,.jpeg,.png", onchange: move |e| async move {
                        let Some(file) = e.files().into_iter().next() else { return };
                        let Ok(bytes) = file.read_bytes().await else { return toast.set("Could not read the file".into()) };
                        match api::put_file("/logo", &bytes).await { Ok(()) => toast.set("✓ Logo saved".into()), Err(m) => toast.set(m) }
                    } }
                }
                img { class: "mb-3 max-h-24", alt: "Current school logo", src: api::url(&format!("/logo?v={}", toast().len())) }
            }
            if kind.single {
                if let Some(r) = first {
                    dl { class: "grid gap-3 sm:grid-cols-2 lg:grid-cols-3",
                        for f in kind.fields {
                            div { key: "{f.name}", class: "border-b border-slate-200 pb-2 dark:border-slate-700",
                                dt { class: "text-xs font-semibold text-slate-500 uppercase dark:text-slate-400", "{f.label}" }
                                dd { class: "break-words", if r[f.name].is_empty() { "—" } else if f.input == "date" { "{show_date(&r[f.name])}" } else { "{r[f.name]}" } }
                            }
                        }
                    }
                } else { div { class: "alert", "Nothing saved yet." } }
            } else {
                div { class: "overflow-x-auto rounded-md border border-slate-200 dark:border-slate-700",
                    table { class: "w-full text-left text-sm",
                        thead { class: "bg-slate-100 dark:bg-slate-700",
                            tr { th { class: "w-12 px-3 py-2", "#" } for f in columns.iter() { th { class: "px-3 py-2", "{f.label}" } } th { class: "px-3 py-2 text-right", "Actions" } }
                        }
                        tbody {
                            for (n, r) in visible {
                                tr { key: "{r[\"id\"]}", class: "border-t border-slate-200 even:bg-slate-50 hover:bg-blue-50 dark:border-slate-700 dark:even:bg-slate-800 dark:hover:bg-slate-700",
                                    td { class: "px-3 py-2", "{n + 1}" }
                                    for f in columns.iter() { td { class: "px-3 py-2 break-words", {shown(f, &r[f.name], &cats)} } }
                                    td { class: "px-3 py-2 text-right whitespace-nowrap",
                                        if student || staff { button { class: "btn btn-sm mr-1", onclick: { let r = r.clone(); move |_| view.set(Some(r.clone())) }, "{view_label(staff)}" } }
                                        if can_write { button { class: "btn btn-sm mr-1", onclick: { let r = r.clone(); move |_| open_form(Some(r.clone())) }, "Edit" } }
                                        if role == Role::Admin { button { class: "btn btn-sm btn-danger", onclick: { let r = r.clone(); move |_| confirm.set(Some(r.clone())) }, "Delete" } }
                                    }
                                }
                            }
                        }
                    }
                }
                if student { crate::academic::Counts { rows: everyone } }
                if total == 0 { div { class: "alert mt-3", "No records found." } }
                div { class: "mt-3 flex items-center justify-between text-sm",
                    span { "{total} record(s) · page {current + 1} of {pages}" }
                    div { class: "flex gap-2",
                        button { class: "btn btn-sm", disabled: current == 0, onclick: move |_| page.set(current - 1), "Previous" }
                        button { class: "btn btn-sm", disabled: current + 1 >= pages, onclick: move |_| page.set(current + 1), "Next" }
                    }
                }
            }
        }
        if modal() {
            Modal { title: if editing().is_some() { format!("Edit: {}", kind.title) } else { format!("Add: {}", kind.title) }, onclose: move |_| modal.set(false),
                RecordForm { kind, form, lookup, toast, save }
            }
        }
        if let Some(r) = view() {
            Modal { title: if staff { "Staff details and photo" } else { "Student details" }, onclose: move |_| view.set(None),
                dl { class: "grid gap-3 sm:grid-cols-2",
                    for f in kind.fields {
                        div { key: "{f.name}", class: "border-b border-slate-200 pb-1 dark:border-slate-700",
                            dt { class: "text-xs font-semibold text-slate-500 uppercase dark:text-slate-400", "{f.label}" }
                            dd { class: "break-words", {shown(f, &r[f.name], &cats)} }
                        }
                    }
                }
                h4 { class: "mt-4 mb-2 font-semibold", "Photo and documents (JPG or PNG)" }
                for (doc, label, kb) in DOCUMENTS.iter().copied().take(if staff { 1 } else { DOCUMENTS.len() }) {
                    div { key: "{doc}", class: "mb-3",
                        a { class: "text-blue-600 underline dark:text-blue-400", href: api::url(&format!("/file/{}/{doc}", r["id"])), target: "_blank", if staff { "Staff photo" } else { "{label}" } }
                        if can_write {
                            input { class: "input", r#type: "file", accept: ".jpg,.jpeg,.png", "aria-label": "Upload {label}, maximum {kb} KB", onchange: { let id = r["id"].clone(); move |e: FormEvent| { let id = id.clone(); async move {
                                let Some(file) = e.files().into_iter().next() else { return };
                                let Ok(bytes) = file.read_bytes().await else { return toast.set("Could not read the file".into()) };
                                match api::put_file(&format!("/file/{id}/{doc}"), &bytes).await {
                                    Ok(()) => toast.set(format!("✓ {label} uploaded")),
                                    Err(m) => toast.set(m),
                                }
                            } } } }
                        }
                    }
                }
            }
        }
        if let Some(r) = confirm() {
            Modal { title: "Confirm delete", onclose: move |_| confirm.set(None),
                p { "Delete “{r[kind.fields[0].name]}”? This cannot be undone." }
                div { class: "mt-4 flex justify-end gap-2",
                    button { class: "btn", onclick: move |_| confirm.set(None), "Cancel" }
                    button { class: "btn btn-danger", onclick: remove, "Delete" }
                }
            }
        }
    }
}

#[component]
pub fn AccountPage(role: Role, me: String, toast: Signal<String>) -> Element {
    let mut old = use_signal(String::new);
    let mut new = use_signal(String::new);
    let mut name = use_signal(String::new);
    let mut pass = use_signal(String::new);
    let mut new_role = use_signal(|| Role::Clerk);
    let mut added = use_signal(|| 0u32);
    rsx! {
        div { class: "card",
            h3 { class: "mb-3 text-lg font-semibold", "Change password" }
            label { class: "label mb-3", "Old password" input { class: "input", r#type: "password", value: "{old}", oninput: move |e| old.set(e.value()) } }
            label { class: "label mb-3", "New password" input { class: "input", r#type: "password", value: "{new}", oninput: move |e| new.set(e.value()) } }
            button { class: "btn btn-primary", onclick: move |_| async move {
                match api::post("/password", &PasswordChange { old_password: old(), new_password: new() }).await {
                    Ok(()) => toast.set("✓ Password changed. Reload the page and log in again.".into()),
                    Err(e) => toast.set(e),
                }
            }, "Change" }
        }
        if role == Role::Admin {
            div { class: "card",
                h3 { class: "mb-3 text-lg font-semibold", "Backup" }
                a { class: "btn btn-primary", href: api::url("/backup"), download: "lokseva-backup.db", "⬇ Download database backup" }
            }
            div { class: "card",
                h3 { class: "mb-3 text-lg font-semibold", "Add user" }
                label { class: "label mb-3", "Username" input { class: "input", value: "{name}", oninput: move |e| name.set(e.value()) } }
                label { class: "label mb-3", "Password" input { class: "input", r#type: "password", value: "{pass}", oninput: move |e| pass.set(e.value()) } }
                label { class: "label mb-3", "Role" select { class: "input", onchange: move |e| new_role.set(Role::parse(&e.value()).unwrap_or(Role::Teacher)),
                    for r in [Role::Clerk, Role::Teacher, Role::Admin] { option { value: r.as_str(), "{r.as_str()}" } }
                } }
                button { class: "btn btn-primary", onclick: move |_| async move {
                    match api::post("/users", &NewUser { username: name(), password: pass(), role: new_role() }).await {
                        Ok(()) => { toast.set("✓ User added".into()); added += 1; name.set(String::new()); pass.set(String::new()); }
                        Err(e) => toast.set(e),
                    }
                }, "Add user" }
            }
        }
        if role == Role::Admin { UserList { added: added(), me: me.clone(), toast } }
    }
}

#[component]
fn UserList(added: u32, me: String, toast: Signal<String>) -> Element {
    let mut version = use_signal(|| 0u32);
    let mut editing = use_signal(|| None::<UserInfo>);
    let mut resetting = use_signal(|| None::<UserInfo>);
    let mut removing = use_signal(|| None::<UserInfo>);
    let mut secret = use_signal(String::new);
    let users = use_resource(use_reactive!(|added| async move { let _ = (added, version()); api::users().await.unwrap_or_default() }));
    rsx! {
        div { class: "card",
            h3 { class: "mb-3 text-lg font-semibold", "Users" }
            div { class: "overflow-x-auto rounded-md border border-slate-200 dark:border-slate-700",
                table { class: "w-full text-left text-sm",
                    thead { class: "bg-slate-100 dark:bg-slate-700", tr { for t in ["Username", "Role", "Actions"] { th { class: "px-3 py-2", "{t}" } } } }
                    tbody { for u in users().unwrap_or_default() {
                        tr { key: "{u.id}", class: "border-t border-slate-200 dark:border-slate-700",
                            td { class: "px-3 py-2", "{u.username}" }
                            td { class: "px-3 py-2", "{u.role.as_str()}" }
                            td { class: "px-3 py-2 whitespace-nowrap",
                                if u.username == me { span { class: "text-slate-500", "Your account" } }
                                else {
                                    button { class: "btn btn-sm mr-1", onclick: { let u = u.clone(); move |_| editing.set(Some(u.clone())) }, "Edit" }
                                    button { class: "btn btn-sm mr-1", onclick: { let u = u.clone(); move |_| { secret.set(String::new()); resetting.set(Some(u.clone())) } }, "Reset password" }
                                    button { class: "btn btn-sm btn-danger", onclick: { let u = u.clone(); move |_| removing.set(Some(u.clone())) }, "Remove" }
                                }
                            }
                        }
                    } }
                }
            }
        }
        if let Some(u) = editing() {
            Modal { title: "Edit user", onclose: move |_| editing.set(None),
                label { class: "label mb-3", "Username"
                    input { class: "input", value: "{u.username}", oninput: move |e| { if let Some(x) = editing.write().as_mut() { x.username = e.value(); } } }
                }
                label { class: "label mb-3", "Role"
                    select { class: "input", onchange: move |e| { if let (Some(x), Some(r)) = (editing.write().as_mut(), Role::parse(&e.value())) { x.role = r; } },
                        for r in [Role::Admin, Role::Clerk, Role::Teacher] { option { value: r.as_str(), selected: u.role == r, "{r.as_str()}" } }
                    }
                }
                button { class: "btn btn-primary", onclick: move |_| async move {
                    let Some(u) = editing() else { return };
                    match api::send(Request::put(&api::url(&format!("/users/{}", u.id))), &UserEdit { username: u.username, role: u.role }).await {
                        Ok(()) => { toast.set("✓ User updated".into()); editing.set(None); version += 1; }
                        Err(e) => toast.set(e),
                    }
                }, "Save" }
            }
        }
        if let Some(u) = resetting() {
            Modal { title: "Reset password", onclose: move |_| resetting.set(None),
                label { class: "label mb-3", "New password for {u.username} (10 or more characters)"
                    input { class: "input", r#type: "password", value: "{secret}", oninput: move |e| secret.set(e.value()) }
                }
                button { class: "btn btn-primary", onclick: move |_| { let id = u.id.clone(); async move {
                    match api::post(&format!("/users/{id}/password"), &PasswordReset { password: secret() }).await {
                        Ok(()) => { toast.set("✓ Password reset".into()); resetting.set(None); secret.set(String::new()); }
                        Err(e) => toast.set(e),
                    }
                } }, "Reset" }
            }
        }
        if let Some(u) = removing() {
            Modal { title: "Remove user", onclose: move |_| removing.set(None),
                p { "Remove {u.username}? They will no longer be able to sign in." }
                div { class: "mt-4 flex justify-end gap-2",
                    button { class: "btn", onclick: move |_| removing.set(None), "Cancel" }
                    button { class: "btn btn-danger", onclick: move |_| { let id = u.id.clone(); async move {
                        removing.set(None);
                        match api::delete(&format!("/users/{id}")).await { Ok(()) => { toast.set("✓ User removed".into()); version += 1; } Err(e) => toast.set(e) }
                    } }, "Remove" }
                }
            }
        }
    }
}
