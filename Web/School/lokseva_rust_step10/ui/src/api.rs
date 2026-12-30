use gloo_net::http::{Request, RequestBuilder, Response};
use shared::Row;

pub const API: &str = match option_env!("API_URL") { Some(u) => u, None => "/api/v1" };
pub fn url(path: &str) -> String { format!("{API}{path}") }

async fn done(r: Result<Response, gloo_net::Error>) -> Result<Response, String> {
    let r = r.map_err(|e| e.to_string())?;
    if r.ok() { Ok(r) } else { Err(r.text().await.unwrap_or_default()) }
}
pub async fn send<T: serde::Serialize>(b: RequestBuilder, body: &T) -> Result<(), String> {
    done(b.json(body).map_err(|e| e.to_string())?.send().await).await.map(|_| ())
}
pub async fn post<T: serde::Serialize>(path: &str, body: &T) -> Result<(), String> { send(Request::post(&url(path)), body).await }
pub async fn list(key: &str) -> Result<Vec<Row>, String> {
    done(Request::get(&url(&format!("/m/{key}"))).send().await).await?.json().await.map_err(|e| e.to_string())
}
pub async fn delete(path: &str) -> Result<(), String> { done(Request::delete(&url(path)).send().await).await.map(|_| ()) }
pub async fn upload(path: &str, data: &[u8]) -> Result<String, String> {
    let body = js_sys::Uint8Array::from(data);
    let req = Request::post(&url(path)).body(body).map_err(|e| e.to_string())?;
    done(req.send().await).await?.text().await.map_err(|e| e.to_string())
}
pub async fn put_file(path: &str, data: &[u8]) -> Result<(), String> {
    let req = Request::put(&url(path)).body(js_sys::Uint8Array::from(data)).map_err(|e| e.to_string())?;
    done(req.send().await).await.map(|_| ())
}
pub async fn get(path: &str) -> Result<Vec<Row>, String> {
    done(Request::get(&url(path)).send().await).await?.json().await.map_err(|e| e.to_string())
}
pub async fn post_text<T: serde::Serialize>(path: &str, body: &T) -> Result<String, String> {
    done(Request::post(&url(path)).json(body).map_err(|e| e.to_string())?.send().await).await?.text().await.map_err(|e| e.to_string())
}
pub fn query(filter: &Row) -> String {
    filter.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k}={}", String::from(js_sys::encode_uri_component(v)))).collect::<Vec<_>>().join("&")
}
pub async fn users() -> Result<Vec<shared::UserInfo>, String> {
    done(Request::get(&url("/users")).send().await).await?.json().await.map_err(|e| e.to_string())
}
