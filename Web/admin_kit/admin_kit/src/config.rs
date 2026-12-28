//! Edit this file for each new project.
use crate::{Route, layout::*, ui::icon};
use dioxus::prelude::*;

fn item(label: &'static str, icon: &'static str, path: &'static str) -> MenuItem {
    MenuItem { label, icon, path, badge: "", children: vec![] }
}

#[component]
pub fn Shell() -> Element {
    let current = use_route::<Route>().to_string();
    let config = LayoutConfig {
        brand: "AdminKit", user: "Demo User", role: "Administrator",
        footer: "© 2026 AdminKit. All rights reserved.", version: "0.2.0",
        menu: vec![
            item("Dashboard", icon::HOME, "/"),
            MenuItem { badge: "7", ..item("Tables", icon::TABLE, "/tables") },
            MenuItem { children: vec![("Forms", "/forms"), ("Buttons", "/elements"), ("Alerts", "/alerts")], ..item("Components", icon::GRID, "") },
        ],
        messages: vec!["Asha: Please check order 101.", "Ravi: Payment is pending."],
        notifications: vec!["7 orders in the sample data"],
    };
    rsx! { AdminLayout { config, current, Outlet::<Route> {} } }
}
