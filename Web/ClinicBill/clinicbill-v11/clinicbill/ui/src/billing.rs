use super::{BTN, INPUT, call, extra::Files, toast};
use dioxus::prelude::*;
use gloo_net::http::Method;
use serde_json::{Value, json};

const TH: &str = "border border-slate-300 bg-slate-100 p-2 text-left";
const TD: &str = "border border-slate-300 p-2";

fn rupees(v: &Value) -> String {
    money(v.as_i64().unwrap_or(0))
}
fn money(p: i64) -> String {
    format!("₹{}.{:02}", p / 100, p % 100)
}
fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().to_string()
}
fn items(v: &Value) -> Vec<Value> {
    serde_json::from_str(v["items"].as_str().unwrap_or("[]")).unwrap_or_default()
}

pub fn encode(v: &str) -> String {
    js_sys::encode_uri_component(v).into()
}
/// yyyy-mm-dd (stored) to dd-mm-yyyy (shown), and back.
pub fn show_date(v: &str) -> String {
    v.split('-').rev().collect::<Vec<_>>().join("-")
}
fn today() -> String {
    let d = js_sys::Date::new_0();
    format!(
        "{}-{:02}-{:02}",
        d.get_full_year(),
        d.get_month() + 1,
        d.get_date()
    )
}

#[component]
pub fn DateInput(value: String, onchange: EventHandler<String>) -> Element {
    let mut typed = use_signal(|| None::<String>);
    // Drop half-typed text once the parent clears the value.
    let shown = match typed() {
        Some(t) if show_date(&t) == value || t == show_date(&value) => t,
        _ => show_date(&value),
    };
    rsx! { input { class: INPUT, placeholder: "DD-MM-YYYY", maxlength: "10", inputmode: "numeric", value: "{shown}",
    oninput: move |e| { let t = e.value(); typed.set(Some(t.clone())); onchange.call(show_date(&t)); } } }
}

#[component]
pub fn Picker(
    resource: &'static str,
    label: String,
    value: String,
    onpick: EventHandler<String>,
) -> Element {
    let mut q = use_signal(String::new);
    let mut chosen = use_signal(String::new);
    let found = use_resource(move || async move {
        let term = q();
        if term.trim().is_empty() {
            return Value::Null;
        }
        call(
            Method::GET,
            format!("{resource}?q={}", encode(term.trim())),
            None,
        )
        .await
        .unwrap_or_default()
    });
    let list = found
        .read()
        .as_ref()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    let name = if value.is_empty() {
        String::new()
    } else if chosen().is_empty() {
        label
    } else {
        chosen()
    };
    let typing = !q().is_empty();
    rsx! { div { class: "relative",
        input { class: INPUT, placeholder: "Type name, regi. no. or mobile", value: if typing { q() } else { name },
            oninput: move |e| { q.set(e.value()); chosen.set(String::new()); onpick.call(String::new()); } }
        if typing { div { class: "absolute z-10 max-h-60 w-full overflow-auto rounded-lg border border-slate-300 bg-white shadow",
            if list.is_empty() { p { class: "p-2 text-slate-500", "No match" } }
            for x in list { button { r#type: "button", class: "block w-full p-2 text-left hover:bg-slate-100",
                onclick: { let x = x.clone(); move |_| { chosen.set(text(&x, "name")); q.set(String::new()); onpick.call(text(&x, "id")); } },
                {text(&x, "name")} " · " {text(&x, "regi_no")} " · " {text(&x, "mobile")} } }
        } }
    } }
}

#[component]
pub fn Bills() -> Element {
    let mut q = use_signal(String::new);
    let mut editing = use_signal(|| None::<Value>);
    let mut viewing = use_signal(|| None::<Value>);
    let mut confirm = use_signal(String::new);
    let mut version = use_signal(|| 0);
    let mut rows = use_resource(move || async move {
        call(Method::GET, format!("bills?q={}", encode(&q())), None)
            .await
            .unwrap_or_default()
    });
    let list = rows
        .read()
        .as_ref()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    if let Some(bill) = viewing() {
        return rsx! { Invoice { bill, onclose: move |_| viewing.set(None) } };
    }
    let key = format!(
        "{}-{}",
        version(),
        editing().map(|b| text(&b, "id")).unwrap_or_default()
    );
    rsx! {
        h1 { class: "mb-4 text-2xl font-bold", "Bill Generate" }
        for k in [key] { BillForm { key: "{k}", bill: editing(), ondone: move |_| { editing.set(None); version += 1; rows.restart(); } } }
        h2 { class: "mb-2 mt-8 text-xl font-bold", "Bill List" }
        Files { resource: "bills", onimport: move |_| {} }
        input { class: "{INPUT} mb-3", placeholder: "Search bill number, patient, type", oninput: move |e| q.set(e.value()) }
        div { class: "overflow-x-auto rounded-xl bg-white shadow",
            table { class: "w-full whitespace-nowrap text-sm",
                thead { tr { for h in ["Bill No.", "Date", "Type", "Patient", "Regi. No.", "Services", "Amount", "Total", "Payment", "Action"] { th { class: TH, "{h}" } } } }
                tbody { for b in list {
                    tr {
                        for k in ["bill_no", "date", "bill_type", "patient_name", "regi_no"] { td { class: TD, {if k == "date" { show_date(&text(&b, k)) } else { text(&b, k) }} } }
                        td { class: TD, {items(&b).iter().map(|x| text(x, "name")).collect::<Vec<_>>().join(", ")} }
                        td { class: TD, {rupees(&b["subtotal_paise"])} }
                        td { class: TD, {rupees(&b["total_paise"])} }
                        td { class: TD, {text(&b, "pay_mode")} }
                        td { class: "{TD} space-x-2",
                            button { class: "text-teal-700", onclick: { let b = b.clone(); move |_| viewing.set(Some(b.clone())) }, "View" }
                            button { class: "text-blue-700", onclick: { let b = b.clone(); move |_| editing.set(Some(b.clone())) }, "Edit" }
                            button { class: "text-red-600", onclick: { let id = text(&b, "id"); move |_| {
                                if confirm() != id { confirm.set(id.clone()); return; }
                                let path = format!("bills/{id}");
                                spawn(async move { match call(Method::DELETE, path, None).await { Ok(_) => { toast("Bill deleted"); rows.restart(); } Err(e) => toast(e) } });
                            } }, if confirm() == text(&b, "id") { "Confirm delete?" } else { "Delete" } }
                        }
                    }
                } }
            }
        }
    }
}

#[component]
fn BillForm(bill: Option<Value>, ondone: EventHandler<()>) -> Element {
    let old = bill.clone().unwrap_or_else(|| json!({ "discount_type": "percent", "discount_value": 0, "bill_type": "OPD", "pay_mode": "Cash", "opd_type": "Orthopedic", "date": today() }));
    let mut f = use_signal({
        let old = old.clone();
        move || {
            let mut v = old.clone();
            let d = old["discount_value"].as_i64().unwrap_or(0);
            v["discount_value"] = (if old["discount_type"] == "amount" {
                d / 100
            } else {
                d
            })
            .to_string()
            .into();
            v
        }
    });
    let mut lines = use_signal({
        let old = old.clone();
        move || {
            let l: Vec<(String, i64)> = items(&old)
                .iter()
                .map(|x| (text(x, "id"), x["qty"].as_i64().unwrap_or(1)))
                .collect();
            if l.is_empty() {
                vec![(String::new(), 1)]
            } else {
                l
            }
        }
    });
    async fn all(name: &str) -> Vec<Value> {
        let mut out = Vec::new();
        for page in 0..20 {
            let v = call(Method::GET, format!("{name}?page={page}"), None)
                .await
                .unwrap_or_default();
            match v.as_array() {
                Some(a) if !a.is_empty() => out.extend(a.clone()),
                _ => break,
            }
        }
        out
    }
    let mut service_data = use_resource(|| all("services"));
    let mut doctors = use_resource(|| all("doctors"));
    let next = use_resource(|| async {
        call(Method::GET, "next-bill".into(), None)
            .await
            .unwrap_or_default()
    });
    let number = bill
        .as_ref()
        .map(|b| text(b, "bill_no"))
        .unwrap_or_else(|| {
            next.read()
                .as_ref()
                .map(|v| text(v, "bill_no"))
                .unwrap_or_default()
        });
    let doctors_list = doctors.read().clone().unwrap_or_default();
    let (mut doctor, mut service, mut cost) = (
        use_signal(String::new),
        use_signal(String::new),
        use_signal(String::new),
    );
    let (mut spec, mut phone, mut addr) = (
        use_signal(String::new),
        use_signal(String::new),
        use_signal(String::new),
    );
    let services = service_data.read().clone().unwrap_or_default();
    let mut set = move |k: &str, v: String| f.write()[k] = Value::String(v);
    let get = move |k: &str| text(&f.read(), k);
    let kept = items(&old);
    let price = |id: &str| {
        kept.iter()
            .chain(services.iter())
            .find(|s| s["id"] == id)
            .and_then(|s| s["price_paise"].as_i64())
            .unwrap_or(0)
    };
    let total: i64 = lines().iter().map(|(s, n)| price(s) * n).sum();
    let value: i64 = get("discount_value").parse().unwrap_or(0);
    let percent = get("discount_type") == "percent";
    let net = (total
        - if percent {
            total * value / 100
        } else {
            value * 100
        })
    .max(0);
    let id = text(&old, "id");
    let editing = !id.is_empty();
    rsx! { form { class: "rounded-xl bg-white p-4 shadow",
        onsubmit: move |e| { e.prevent_default(); let id = id.clone(); spawn(async move {
            let mut body = serde_json::Map::new();
            for k in shared::RESOURCES[3].fields { body.insert(k.to_string(), text(&f(), k).into()); }
            body.insert("items".into(), lines().iter().map(|(s, n)| format!("{s}:{n}")).collect::<Vec<_>>().join(",").into());
            if f()["discount_type"] == "amount" { body.insert("discount_value".into(), value.saturating_mul(100).to_string().into()); }
            let (m, path) = if id.is_empty() { (Method::POST, "bills".to_string()) } else { (Method::PUT, format!("bills/{id}")) };
            match call(m, path, Some(Value::Object(body).to_string())).await { Ok(_) => { toast("Bill saved"); ondone.call(()); } Err(e) => toast(e) }
        }); },
        div { class: "grid gap-3 sm:grid-cols-2 xl:grid-cols-3",
            label { class: "text-sm", "Bill No. (automatic)" input { class: "{INPUT} bg-slate-100", readonly: true, value: "{number}" } }
            label { class: "text-sm", "Bill Date" DateInput { value: get("date"), onchange: move |v| set("date", v) } }
            for (k, label) in [("opd_no", "OPD Number"), ("ipd_no", "IPD Number")] {
                label { class: "text-sm", "{label}" input { class: INPUT, placeholder: "Automatic if left blank", value: get(k), oninput: move |e| set(k, e.value()) } }
            }
            label { class: "text-sm", "Consultant I/C" select { class: INPUT, onchange: move |e| set("doctor", e.value()),
                option { value: "", selected: get("doctor").is_empty(), "Select doctor" }
                if !get("doctor").is_empty() && !doctors_list.iter().any(|d| text(d, "name") == get("doctor")) { option { value: get("doctor"), selected: true, {get("doctor")} } }
                for d in doctors_list.clone() { option { value: text(&d, "name"), selected: text(&d, "name") == get("doctor"), {text(&d, "name")} " - " {text(&d, "specialization")} } }
            } }
            for (k, label, options) in [("opd_type", "OPD Type", vec!["Orthopedic", "Gynecologist"]), ("bill_type", "Bill Type", vec!["OPD", "IPD", "Sonography", "RECEPT"]), ("pay_mode", "Payment Mode", vec!["Cash", "Credit Card", "Debit Card", "UPI", "Online Transfer"])] {
                label { class: "text-sm", "{label}" select { class: INPUT, onchange: move |e| set(k, e.value()), for o in options { option { value: o, selected: get(k) == o, "{o}" } } } }
            }
            div { class: "text-sm", "Patient" Picker { resource: "patients", label: get("patient_name"), value: get("patient_id"), onpick: move |v| set("patient_id", v) } }
        }
        details { class: "mt-3 rounded-lg border border-slate-200 p-3",
            summary { class: "cursor-pointer text-teal-700", "Admin: add a doctor or service" }
            div { class: "mt-2 grid gap-2 sm:grid-cols-3",
                input { class: INPUT, placeholder: "Doctor name", value: "{doctor}", oninput: move |e| doctor.set(e.value()) }
                input { class: INPUT, placeholder: "Specialization", value: "{spec}", oninput: move |e| spec.set(e.value()) }
                input { class: INPUT, placeholder: "Mobile", value: "{phone}", oninput: move |e| phone.set(e.value()) }
                input { class: INPUT, placeholder: "Address", value: "{addr}", oninput: move |e| addr.set(e.value()) }
                button { r#type: "button", class: BTN, onclick: move |_| { spawn(async move {
                    match call(Method::POST, "doctors".into(), Some(json!({ "name": doctor(), "specialization": spec(), "mobile": phone(), "address": addr() }).to_string())).await { Ok(_) => { doctor.set(String::new()); spec.set(String::new()); phone.set(String::new()); addr.set(String::new()); doctors.restart(); toast("Doctor added"); } Err(e) => toast(e) }
                }); }, "Add doctor" }
                input { class: INPUT, placeholder: "Service name", value: "{service}", oninput: move |e| service.set(e.value()) }
                input { class: INPUT, placeholder: "Cost in ₹", r#type: "number", value: "{cost}", oninput: move |e| cost.set(e.value()) }
                button { r#type: "button", class: BTN, onclick: move |_| { spawn(async move {
                    let paise = cost().parse::<u64>().map(|r| r.saturating_mul(100).to_string()).unwrap_or_default();
                    match call(Method::POST, "services".into(), Some(json!({ "name": service(), "price_paise": paise }).to_string())).await { Ok(_) => { service.set(String::new()); cost.set(String::new()); service_data.restart(); toast("Service added"); } Err(e) => toast(e) }
                }); }, "Add service" }
            }
        }
        div { class: "mt-4 overflow-x-auto", table { class: "w-full min-w-[36rem]",
            thead { tr { for h in ["Sr.No.", "Services", "Quantity / Days", "Price", "Amount", "Action"] { th { class: TH, "{h}" } } } }
            tbody { for (i, (sid, qty)) in lines().into_iter().enumerate() {
                tr {
                    td { class: TD, "{i + 1}" }
                    td { class: TD, select { class: INPUT, onchange: move |e| lines.write()[i].0 = e.value(),
                        option { value: "", selected: sid.is_empty(), "Select item" }
                        for s in services.clone() { option { value: text(&s, "id"), selected: s["id"] == sid.as_str(), {text(&s, "name")} } }
                    } }
                    td { class: TD, input { class: INPUT, r#type: "number", min: "1", value: "{qty}", oninput: move |e| lines.write()[i].1 = e.value().parse().unwrap_or(0) } }
                    td { class: TD, {money(price(&sid))} }
                    td { class: TD, {money(price(&sid) * qty)} }
                    td { class: TD, button { r#type: "button", class: "text-red-600", disabled: lines.read().len() == 1, onclick: move |_| { lines.write().remove(i); }, "Remove" } }
                }
            } }
        } }
        button { r#type: "button", class: "mt-2 text-teal-700", onclick: move |_| lines.write().push((String::new(), 1)), "+ Add item" }
        div { class: "ml-auto mt-3 grid max-w-sm gap-2",
            p { class: "text-right", "Total: {money(total)}" }
            div { class: "flex gap-2",
                input { class: INPUT, r#type: "number", min: "0", title: "Discount", value: get("discount_value"), oninput: move |e| set("discount_value", e.value()) }
                select { class: INPUT, onchange: move |e| set("discount_type", e.value()), option { value: "percent", selected: percent, "per (%)" } option { value: "amount", selected: !percent, "cash (₹)" } }
            }
            p { class: "text-right text-lg font-bold", "Grand Total: {money(net)}" }
            button { class: BTN, if editing { "Update bill" } else { "Save bill" } }
            if editing { button { r#type: "button", onclick: move |_| ondone.call(()), "Cancel edit" } }
        }
    } }
}

#[component]
fn Invoice(bill: Value, onclose: EventHandler<()>) -> Element {
    let t = |k: &str| text(&bill, k);
    let total = bill["total_paise"].as_i64().unwrap_or(0);
    let subtotal = bill["subtotal_paise"].as_i64().unwrap_or(0);
    let rounded = (total + 50) / 100 * 100;
    let off = rounded - total;
    let details = [
        ("Name", t("patient_name")),
        ("Bill No.", t("bill_no")),
        ("Address", t("address")),
        ("Date", show_date(&t("date"))),
        ("Mobile No.", t("mobile")),
        ("IPD No.", t("ipd_no")),
        ("Regi. No.", t("regi_no")),
        ("OPD No.", t("opd_no")),
        ("OPD Type", t("opd_type")),
        ("Payment Mode", t("pay_mode")),
        ("Consultant I/C", t("doctor")),
    ];
    let sums = [
        ("Total Amount", money(subtotal)),
        ("Concession Allowed", money(subtotal - total)),
        ("Sub Total", money(total)),
        (
            "Round off",
            format!("{}{}", if off < 0 { "-" } else { "+" }, money(off.abs())),
        ),
        ("Grand Total", money(rounded)),
    ];
    rsx! { section { class: "mx-auto max-w-3xl bg-white p-4 text-sm",
        h2 { class: "text-center text-xl font-bold", "Nursing Home" }
        p { class: "text-center", "40, Bharat Nagar, Solapur - 413 001 Ph.: 1234567, 1234567" }
        h3 { class: "my-2 border-y border-slate-400 py-1 text-center font-bold", "BILL - {t(\"bill_type\")}" }
        div { class: "grid grid-cols-2 gap-x-4", for (k, v) in details { p { b { "{k}: " } "{v}" } } }
        table { class: "mt-3 w-full",
            thead { tr { for h in ["Items", "Quantity / Days", "Price", "Amount"] { th { class: TH, "{h}" } } } }
            tbody {
                for (i, x) in items(&bill).into_iter().enumerate() { tr {
                    td { class: TD, "{i + 1}) " {text(&x, "name")} }
                    td { class: TD, {x["qty"].to_string()} }
                    td { class: TD, {rupees(&x["price_paise"])} }
                    td { class: TD, {money(x["qty"].as_i64().unwrap_or(0) * x["price_paise"].as_i64().unwrap_or(0))} }
                } }
                for (k, v) in sums { tr { td { class: "{TD} text-right font-bold", colspan: "3", "{k}" } td { class: TD, "{v}" } } }
            }
        }
        p { class: "mt-3", "Rs. (in words): {shared::words((rounded / 100) as u64)} only" }
        div { class: "mt-16 flex justify-between", p { "For C.M.O." } p { "For Nursing Home" } }
        div { class: "mt-4 space-x-3 print:hidden",
            button { class: BTN, onclick: move |_| { document::eval("window.print()"); }, "Print" }
            button { onclick: move |_| onclose.call(()), "Back" }
        }
    } }
}

#[component]
pub fn Dashboard() -> Element {
    let stats = use_resource(|| async {
        call(Method::GET, "stats".into(), None)
            .await
            .unwrap_or_default()
    });
    let (mut from, mut to) = (use_signal(String::new), use_signal(String::new));
    let report = use_resource(move || async move {
        call(
            Method::GET,
            format!("reports?from={}&to={}", from(), to()),
            None,
        )
        .await
        .unwrap_or_default()
    });
    let c = stats.read().clone().unwrap_or_default();
    let rows = report
        .read()
        .as_ref()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    rsx! {
        h1 { class: "mb-4 text-2xl font-bold", "Dashboard" }
        div { class: "grid gap-3 sm:grid-cols-3",
            for k in ["patients", "appointments", "bills"] { div { class: "rounded-xl bg-teal-600 p-4 text-white", p { "{k}" } p { class: "text-3xl", "{c[0][k]}" } } }
        }
        h2 { class: "mt-6 font-bold", "Collection report" }
        div { class: "my-2 grid gap-3 sm:grid-cols-2",
            DateInput { value: from(), onchange: move |v| from.set(v) }
            DateInput { value: to(), onchange: move |v| to.set(v) }
        }
        for r in rows { p { class: "border-b py-2", {r["bill_type"].as_str().unwrap_or_default()} ": {r[\"bills\"]} bills, {rupees(&r[\"total_paise\"])}" } }
    }
}
