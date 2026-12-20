#[cfg(debug_assertions)]
pub const URL: &str = "http://localhost:5173/";
#[cfg(not(debug_assertions))]
pub const URL: &str = "tauri://localhost/";

#[cfg(debug_assertions)]
pub const ORIGIN: &str = "http://localhost:5173";
#[cfg(all(not(debug_assertions), windows))]
pub const ORIGIN: &str = "http://tauri.localhost";
#[cfg(all(not(debug_assertions), not(windows)))]
pub const ORIGIN: &str = "tauri://localhost";

pub fn can_navigate(url: &str) -> bool {
    url.strip_prefix(ORIGIN)
        .is_some_and(|path| path.starts_with('/'))
}

#[cfg(not(debug_assertions))]
pub fn asset(path: &str) -> http::Response<Vec<u8>> {
    if !matches!(path, "/" | "/index.html") {
        return http::Response::builder()
            .status(404)
            .body(Vec::new())
            .unwrap();
    }
    let page = include_bytes!(concat!(env!("OUT_DIR"), "/index.deflate"));
    let html = miniz_oxide::inflate::decompress_to_vec(page).expect("invalid embedded frontend");
    http::Response::builder()
        .header("Content-Type", "text/html; charset=utf-8")
        .body(html)
        .unwrap()
}
