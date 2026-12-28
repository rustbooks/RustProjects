# AdminKit: AdminLTE-style UI in Dioxus 0.7 + Tailwind 4

## Run
    rustup target add wasm32-unknown-unknown
    cargo install dioxus-cli --version 0.7.12 --locked
    dx serve --platform web        # Tailwind is built from tailwind.css
    cargo test                     # validator tests
    cargo install cargo-audit --locked && cargo audit

## Release build
    dx build --release --platform web        # output: target/dx/admin_kit/release/web/public
    dx bundle --release --platform desktop   # installer for the current OS
    dx bundle --release --platform android   # needs the Android SDK and NDK
Upload the `public` folder to a static host and send unknown paths to `index.html`.

## Use one component in another project
1. Add `dioxus = { version = "0.7.12", features = ["router", "web"] }`.
2. Copy the files listed below into `src/` and declare each with `mod name;`.
3. Copy `tailwind.css` to the project root, create an empty `assets/tailwind.css`, and load it in your root component:
   `document::Stylesheet { href: asset!("/assets/tailwind.css") }`

Copying a whole file is simplest. To take only one component, copy its function, its items in "Needs",
and `use dioxus::prelude::*;`. Unused code only causes warnings.

| Component | File | Needs | Example |
|---|---|---|---|
| Card | ui.rs | none | `Card { title: "Sales", "Body" }` |
| Button | ui.rs | Color | `Button { color: Color::Success, "Save" }` |
| Badge | ui.rs | Color | `Badge { color: Color::Danger, "New" }` |
| Icon | ui.rs | icon paths | `Icon { d: icon::HOME }` |
| StatBox | ui.rs | Icon, icon, a Router | `StatBox { value: "150", label: "Orders", color: "from-blue-600 to-indigo-600" }` |
| Progress | ui.rs | none | `Progress { label: "Done", percent: 70 }` |
| Table | ui.rs | none | `Table { columns: vec!["Name".to_string()], tr { td { "Asha" } } }` |
| DataTable | ui.rs | INPUT | `DataTable { columns, rows, page_size: 10 }` (both `Vec`s of `String`) |
| Modal | ui.rs | none | `Modal { open, title: "Info", "Text" }` |
| Drawer | ui.rs | none | `Drawer { open, title: "Filters", "Text" }` |
| Dropdown | ui.rs | none | `Dropdown { label: "Menu", trigger: rsx! { "⋮" }, p { "Item" } }` |
| Input | form.rs | INPUT, validate.rs | `Input { label: "Email", value: email, rules: vec![Rule::Email] }` |
| Select | form.rs | INPUT | `Select { label: "Type", value: kind, options }` |
| Check | form.rs | none | `Check { label: "Active", checked: active, switch: true }` |
| AdminLayout | layout.rs | ui.rs, form.rs, validate.rs, `Dark` from main.rs, a Router | see `config.rs` |

`open` is `use_signal(|| false)`, `email` and `kind` are `use_signal(String::new)`, `active` is a bool signal.

## Validators (validate.rs)
`check(&value, &[Rule::Required, Rule::Email])` returns "" when valid.
Rules: Required, Email, Password, Username, Phone, HttpsUrl, MinLen(n), MaxLen(n), Range(a, b).
`Input` validates when the field loses focus. On submit, run `check` again as `pages.rs` does.

## Gradients (gradient.rs)
`Card { title: "Hi", class: gradient::OCEAN, "Body" }`, or `div { class: gradient::SUNSET }`.
Linear: OCEAN, EMERALD. Three-stop: SUNSET, NIGHT. Angled: ANGLE. Radial: RADIAL. Conic: CONIC. Soft: PASTEL.
Directions: `bg-linear-to-{t,tr,r,br,b,bl,l,tl}` or an angle such as `bg-linear-45`. Stops: `from-*`, `via-*`, `to-*`.
Use dark gradients behind text blocks; keep tables on plain or PASTEL backgrounds so they stay readable.

## Security checklist before production
- Login is a demo and every page is reachable without signing in.
- Authenticate and authorise on the server, and validate every input there again.
- Never put secrets or API keys in this front end.
- Serve over HTTPS with security headers. Test any Content-Security-Policy: full screen uses `document::eval`.
- Run `cargo audit` regularly and keep `Cargo.lock` in version control.

## Alerts, toasts and dialogs (alerts.rs)
Needs ui.rs, validate.rs, `tailwind.css` (for the `countdown` keyframes). Times are in milliseconds (500 is half a second); 0 means no auto-close.

    Alert { title: "Saved", dismissible: true, auto_close_ms: 2000 }
    // Wrap the app once: ToastProvider { Router::<Route> {} }
    let mut toast: Toaster = use_context();
    toast.show(Color::Success, "Saved", 1000);
    AlertDialog { open, title: "Notice", message: "Done", auto_close_ms: 0 }
    ConfirmDialog { open, title: "Delete?", message: "Cannot be undone.", on_confirm: move |_| {} }
    PromptDialog { open, title: "Rename", label: "Name", rules: vec![Rule::Required], on_submit: move |text: String| {} }
