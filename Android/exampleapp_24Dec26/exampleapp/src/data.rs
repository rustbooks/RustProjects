//! Data access: talks to the Kotlin bridge.
use dioxus::prelude::*;
pub type Incoming = (String, String, String); // uri, name, content
pub const POLL: &str = "for(;;){const p=window.Android?Android.take():'';dioxus.send(p?JSON.parse(p):null);await new Promise(r=>setTimeout(r,1500))}";
pub async fn save(uri: String, text: String) -> bool {
    let e = document::eval("const [u,t]=await dioxus.recv();return Android.save(u,t)");
    e.send((uri, text)).is_ok() && e.join::<bool>().await.unwrap_or(false)
}
pub fn put(key: String, val: String) {
    let _ = document::eval("const [k,v]=await dioxus.recv();Android.put(k,v)").send((key, val));
}
pub async fn get(key: String) -> String {
    let e = document::eval("const k=await dioxus.recv();return window.Android?Android.get(k):''");
    let _ = e.send(key);
    e.join::<String>().await.unwrap_or_default()
}
pub fn pick() { document::eval("Android.pick()"); }
pub fn save_as(name: String, text: String) {
    let _ = document::eval("const [n,t]=await dioxus.recv();Android.saveAs(n,t)").send((name, text));
}
