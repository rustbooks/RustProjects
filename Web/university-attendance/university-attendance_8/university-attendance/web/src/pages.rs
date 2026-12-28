use crate::ui::*;
use dioxus::prelude::*;
use serde_json::{Value, json};

const CATEGORY: &str = "select:permanent|contractual|guest|non-teaching|research";
const TWO: &str = "grid items-start gap-4 lg:grid-cols-2";

fn or_dash(v: &Value) -> String { let t = text(v); if t.is_empty() { "--:--".into() } else { t } }
fn head(names: &[&str]) -> Vec<String> { names.iter().map(|s| s.to_string()).collect() }
/// Leave, correction and lecture requests this user can decide.
pub fn approvals(d: &Value) -> Vec<Value> { list(&d["records"]["tasks"]).into_iter().filter(|t| t["own"] != true).collect() }

#[component]
fn Item(t: Value) -> Element {
    let ctx = use_context::<Ctx>();
    let mut comment = use_signal(String::new);
    let need = t["comment"] == true;
    rsx! { div { class: "space-y-2 border-t pt-2", p { class: "break-words", {text(&t["text"])} }
        if t["comment"] == true { input { class: INPUT, placeholder: if t["own"] == true { "Reason for revocation" } else { "Comment (needed unless approving)" }, aria_label: "Comment", value: "{comment}", oninput: move |e| comment.set(e.value()) } }
        div { class: "flex flex-wrap gap-2", for b in list(&t["buttons"]) {
            button { class: match text(&b[0]).as_str() { "Approve" => BTN, "Hold" => "rounded-md bg-amber-500 px-4 py-2.5 font-semibold text-white", "Return" => "rounded-md bg-slate-600 px-4 py-2.5 font-semibold text-white", _ => "rounded-md bg-red-600 px-4 py-2.5 font-semibold text-white" },
                onclick: { let (url, body) = (text(&t["url"]), b[1].clone()); move |_| { let mut body = body.clone(); if need { body["comment"] = json!(comment()); } send(ctx, url.clone(), body, "Done.") } }, {text(&b[0])} }
        } }
    } }
}
#[component]
fn Actions(title: String, items: Vec<Value>) -> Element {
    rsx! { Card { title,
        if items.is_empty() { p { class: "text-slate-500", "Nothing waiting." } }
        for t in items { Item { key: "{t[\"url\"]}{t[\"text\"]}", t: t.clone() } }
    } }
}

#[component]
pub fn Dashboard(d: Value) -> Element {
    let ctx = use_context::<Ctx>();
    let punch = move |_| {
        let mut toast = ctx.toast;
        toast.set(Some((true, "Finding your location...".into())));
        spawn(async move {
            let mut js = document::eval("navigator.geolocation ? navigator.geolocation.getCurrentPosition(p => dioxus.send({lat:p.coords.latitude, lon:p.coords.longitude, accuracy:p.coords.accuracy}), () => dioxus.send(null), {enableHighAccuracy:true, maximumAge:0, timeout:15000}) : dioxus.send(null)");
            match js.recv::<Value>().await {
                Ok(v) if !v.is_null() => send(ctx, "/api/punch".into(), v, "Attendance recorded."),
                _ => toast.set(Some((false, "Allow location access, then retry.".into()))),
            }
        });
    };
    let colors = ["bg-sky-600", "bg-emerald-600", "bg-amber-600", "bg-rose-600"];
    rsx! {
        div { class: "grid grid-cols-2 gap-3 lg:grid-cols-4",
            for (i, b) in list(&d["records"]["balances"]).into_iter().enumerate() { Stat { value: b["left"].to_string(), label: format!("{} days left in {}", text(&b["kind"]), text(&d["day"]).chars().skip(6).collect::<String>()), color: colors[i % 4] } }
        }
        div { class: TWO,
            Card { title: format!("Today, {}", text(&d["day"])),
                p { class: "text-3xl font-bold", {format!("{}  to  {}", or_dash(&d["in"]), or_dash(&d["out"]))} }
                if text(&d["out"]).is_empty() { button { class: "{BTN} w-full py-4 text-lg", onclick: punch, if text(&d["in"]).is_empty() { "Check in" } else { "Check out" } } }
            }
            if text(&d["role"]) != "employee" { Card { title: "Team today", p { {text(&d["records"]["today"])} } p { {format!("{} request(s) waiting for approval", approvals(&d).len())} } } }
        }
    }
}

#[component]
fn MonthView(month: String, email: String) -> Element {
    let data = use_resource(use_reactive!(|(month, email)| async move { call(&format!("/api/month/{month}?email={}", email.replace('+', "%2B")), None).await }));
    let view = data.read().clone();
    match view {
        Some(Ok(v)) => rsx! { Card { title: format!("Attendance: {}", text(&v["title"])),
            div { class: "flex flex-wrap gap-2", for s in grid(&v["stats"]) { span { class: "rounded-md bg-slate-100 px-3 py-1 text-sm", "{s[0]}: " b { "{s[1]}" } } } }
            Table { head: strings(&v["head"]), rows: grid(&v["rows"]) }
        } },
        Some(Err(e)) => rsx! { p { class: "text-red-700", "{e}" } },
        None => rsx! { p { "Loading..." } },
    }
}
#[component]
fn MonthPicker(months: Vec<String>, month: Signal<String>) -> Element {
    let mut month = month;
    rsx! { label { class: "block max-w-xs text-sm font-medium", "Month"
        select { class: INPUT, onchange: move |e| month.set(e.value()), for m in months { option { value: "{m}", selected: m == month(), {month_label(&m)} } } }
    } }
}

#[component]
pub fn Attendance(d: Value) -> Element {
    let months = strings(&d["records"]["months"]);
    let month = use_signal(|| months.first().cloned().unwrap_or_default());
    rsx! {
        MonthPicker { months, month }
        MonthView { month: month(), email: "" }
        Card { title: "Guest lectures", Table { head: head(&["Date", "Subject", "Lectures", "Status"]), rows: grid(&d["records"]["lectures"]) } }
        PostForm { title: "Record guest lectures", url: "/api/lectures", fields: vec![f("day", "Date", "date"), f("subject", "Subject or class", "text"), f("count", "Number of lectures", "number")] }
        PostForm { title: "Missed punch correction", url: "/api/correction", fields: vec![f("day", "Date", "date"), f("in", "In time", "time"), f("out", "Out time", "time"), f("reason", "Reason", "text")] }
    }
}

#[component]
pub fn Team(d: Value) -> Element {
    let months = strings(&d["records"]["months"]);
    let month = use_signal(|| months.first().cloned().unwrap_or_default());
    let mut email = use_signal(String::new);
    let data = use_resource(move || async move { call(&format!("/api/summary/{}", month()), None).await });
    let v = data.read().clone().and_then(|r| r.ok()).unwrap_or_default();
    rsx! {
        MonthPicker { months, month }
        Card { title: "Monthly summary",
            if ["admin", "hr"].contains(&text(&d["role"]).as_str()) { a { class: "{BTN} inline-block", href: "/api/report/{month}", target: "_blank", "Download CSV" } }
            Table { head: strings(&v["head"]), rows: grid(&v["rows"]), pick: move |r: Vec<String>| email.set(r[1].clone()) }
        }
        if !email().is_empty() { MonthView { month: month(), email: email() } }
    }
}

#[component]
pub fn Leave(d: Value) -> Element {
    let kinds = format!("select:{}", strings(&d["records"]["kinds"]).join("|"));
    let mine = grid(&d["records"]["my_leaves"]);
    let cancel: Vec<Value> = list(&d["records"]["tasks"]).into_iter().filter(|t| t["own"] == true).collect();
    rsx! {
        div { class: TWO,
            PostForm { title: "Apply for leave", url: "/api/leaves", fields: vec![f("kind", "Type", &kinds), f("from", "From", "date"), f("to", "To", "date"), f("reason", "Reason", "text"), f("substitute", "Substitute (optional)", "text")] }
            Actions { title: "Cancel or revoke", items: cancel }
        }
        Card { title: "My leave", Table { head: head(&["Request", "Status"]), rows: mine } }
        div { class: TWO,
            Card { title: "Leave ledger", Table { head: head(&["Entry"]), rows: strings(&d["records"]["ledger"]).into_iter().map(|s| vec![s]).collect::<Vec<_>>() } }
            Card { title: "Holidays this year", Table { head: head(&["Holiday"]), rows: strings(&d["records"]["holidays"]).into_iter().map(|s| vec![s]).collect::<Vec<_>>() } }
        }
    }
}

#[component]
pub fn Approvals(d: Value) -> Element { rsx! { Actions { title: "Waiting for your approval", items: approvals(&d) } } }

#[component]
pub fn Employees(d: Value) -> Element {
    let mut tab = use_signal(|| 0usize);
    let mut chosen = use_signal(String::new);
    let person = |extra: bool| {
        let mut v = vec![f("email", "Email", "email"), f("department", "Department (Dean: comma list or *)", "text"), f("joined", "Joining date", "date"), f("category", "Category", CATEGORY), f("designation", "Designation", "text")];
        if extra { v.extend([f("name", "Name", "text"), f("password", "Temporary password (12+ characters)", "password"), f("role", "Role", "select:employee|hod|dean|hr|admin")]); }
        else { v.extend([f("role", "Role (blank keeps it)", "select:employee|hod|dean|hr|admin|disabled"), f("password", "Reset password", "password")]); }
        v
    };
    rsx! {
        Tabs { names: head(&["All employees", "Add", "Edit", "Import"]), tab }
        if tab() == 0 { Card { title: "Employees", Table { head: head(&["Name", "Email", "Role", "Department"]), rows: grid(&d["staff"]), pick: move |r: Vec<String>| { chosen.set(r[1].clone()); tab.set(2); } } } }
        if tab() == 1 { PostForm { title: "Add employee", url: "/api/users", fields: person(true) } }
        if tab() == 2 { PostForm { title: "Edit employee", url: "/api/users/update", fields: person(false), preset: chosen() } }
        if tab() == 3 { PostForm { title: "Import employees", url: "/api/manage/import", fields: vec![f("csv", "One per line: name,email,password,role,department,category,joining date (DD-MM-YYYY)", "textarea")] } }
    }
}

#[component]
pub fn Settings(d: Value) -> Element {
    let tab = use_signal(|| 0usize);
    rsx! {
        Tabs { names: head(&["Calendar", "Leave rules", "Shifts and campus"]), tab }
        if tab() == 0 { div { class: TWO,
            PostForm { title: "Holiday (blank name removes it)", url: "/api/manage/holiday", fields: vec![f("day", "Date", "date"), f("name", "Name", "text")] }
            PostForm { title: "Close or reopen a month", url: "/api/manage/close", fields: vec![f("month", "Month (MM-YYYY)", "month"), f("reason", "Reason (only to reopen)", "text")] }
            PostForm { title: "Manual attendance", url: "/api/correction", fields: vec![f("email", "Employee email", "email"), f("day", "Date", "date"), f("in", "In time", "time"), f("out", "Out time", "time"), f("reason", "Reason", "text")] }
            PostForm { title: "Upload attendance or biometric punches", url: "/api/manage/attendance", fields: vec![f("csv", "email,DD-MM-YYYY,HH:MM (more times optional)", "textarea")] }
            Card { title: "Closed months", p { {strings(&d["records"]["closed"]).iter().map(|m| month_label(m)).collect::<Vec<_>>().join(", ")} } }
        } }
        if tab() == 1 { div { class: TWO,
            PostForm { title: "Leave type", url: "/api/manage/rule", fields: vec![f("kind", "Leave type", "text"), f("quota", "Days per year", "number"), f("count_off", "Count holidays and weekly offs", "select:no|yes")] }
            PostForm { title: "Days by category", url: "/api/manage/quota", fields: vec![f("category", "Category", CATEGORY), f("kind", "Leave type", "text"), f("days", "Days per year", "number")] }
            PostForm { title: "Adjust a balance", url: "/api/manage/balance", fields: vec![f("email", "Employee email", "email"), f("kind", "Leave type", "text"), f("days", "Days (+ or -)", "text"), f("note", "Note", "text")] }
        } }
        if tab() == 2 { div { class: TWO,
            PostForm { title: "Shift and late rules", url: "/api/manage/shift", fields: vec![f("category", "Category", CATEGORY), f("start", "Start", "time"), f("end", "End", "time"), f("grace", "Grace minutes", "number"), f("full_hours", "Hours for a full day", "number")] }
            if text(&d["role"]) == "admin" { PostForm { title: "Additional campus (blank latitude removes)", url: "/api/manage/campus", fields: vec![f("name", "Name", "text"), f("lat", "Latitude", "text"), f("lon", "Longitude", "text"), f("radius", "Radius in metres", "number")] } }
        } }
    }
}

#[component]
pub fn Audit(d: Value) -> Element {
    rsx! { Card { title: "Latest 50 actions", Table { head: head(&["Entry"]), rows: strings(&d["records"]["audit"]).into_iter().map(|s| vec![s]).collect::<Vec<_>>() } } }
}
#[component]
pub fn Profile(d: Value) -> Element {
    let ctx = use_context::<Ctx>();
    let mut secret = use_signal(String::new);
    let setup = move |_| { let mut toast = ctx.toast; spawn(async move { match call("/api/2fa/setup", Some(json!({}))).await { Ok(v) => secret.set(text(&v["secret"])), Err(e) => toast.set(Some((false, e))) } }); };
    let on = d["two_step"] == true;
    rsx! { div { class: TWO,
        Card { title: if on { "Two-step login is on" } else { "Two-step login is off" },
            if !on { button { class: BTN, onclick: setup, "Set up" } }
            if !on && !secret().is_empty() { p { "Add this key to an authenticator app (time based):" } p { class: "break-all font-mono text-lg", "{secret}" } }
        }
        PostForm { title: if on { "Turn two-step login off" } else { "Confirm two-step login" }, url: "/api/2fa", fields: vec![f("code", "6-digit code", "text")] }
        Card { title: "My profile", p { {text(&d["name"])} } p { class: "capitalize", {text(&d["role"])} } }
        PostForm { title: "Change password", url: "/api/password", fields: vec![f("current", "Current password", "password"), f("new", "New password (12+ characters)", "password")] }
    } }
}
