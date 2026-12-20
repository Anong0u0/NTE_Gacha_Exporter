use std::fs;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::sync::atomic::Ordering;

use nte_core::{AssetsPackManifest, validate_assets_pack_manifest};

use crate::error::{ApiError, api_error};
use crate::state::{AppState, with_store};

pub(crate) fn current_dir(root: &Path) -> PathBuf {
    root.join("app").join("assets-pack").join("current")
}

#[cfg(windows)]
pub(crate) fn map_asset_directory(webview: &wry::WebView, directory: &Path, state: &AppState) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS, ICoreWebView2_3,
    };
    use windows::core::{HSTRING, Interface, w};
    use wry::WebViewExtWindows;

    // Serve just the image directory off the UI thread. Older runtimes use nteasset.
    if let Ok(core) = webview.webview().cast::<ICoreWebView2_3>() {
        let mapped = unsafe {
            core.SetVirtualHostNameToFolderMapping(
                w!("nteassets.localhost"),
                &HSTRING::from(directory.as_os_str()),
                COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS,
            )
        };
        state.mapped_assets.store(mapped.is_ok(), Ordering::Relaxed);
    }
}

pub(crate) fn asset_urls(state: &AppState) -> Result<Vec<(String, String, String)>, ApiError> {
    let root = with_store(state, |store| Ok(store.root().to_path_buf()))?;
    let Ok(manifest) = read_bundled_manifest(&root) else {
        return Ok(Vec::new());
    };
    #[cfg(windows)]
    let base = if state.mapped_assets.load(Ordering::Relaxed) {
        "https://nteassets.localhost/"
    } else {
        "http://nteasset.localhost/assets/"
    };
    #[cfg(not(windows))]
    let base = "nteasset://localhost/assets/";

    Ok(manifest
        .assets
        .into_iter()
        .map(|asset| {
            let path = asset
                .pack_path
                .strip_prefix("assets/")
                .expect("validated pack path");
            (asset.asset_ref, asset.kind, format!("{base}{path}"))
        })
        .collect())
}

fn read_bundled_manifest(root: &Path) -> Result<AssetsPackManifest, ApiError> {
    let bytes = fs::read(current_dir(root).join("manifest.json")).map_err(api_error)?;
    let manifest: AssetsPackManifest = serde_json::from_slice(&bytes).map_err(api_error)?;
    validate_assets_pack_manifest(&manifest).map_err(api_error)?;
    Ok(manifest)
}

fn resolve_protocol_path(root: &Path, uri_path: &str) -> Result<PathBuf, String> {
    let path = uri_path.trim_start_matches('/');
    if path.contains("..")
        || path.contains('\\')
        || path.contains(':')
        || !path.starts_with("assets/")
        || !path.ends_with(".webp")
    {
        return Err("invalid asset path".to_string());
    }
    Ok(current_dir(root).join(path))
}

pub(crate) fn assets_protocol_response(
    root: &Path,
    request: http::Request<Vec<u8>>,
) -> http::Response<Vec<u8>> {
    match resolve_protocol_path(root, request.uri().path()) {
        Ok(path) => match fs::read(path) {
            Ok(bytes) => response(200, "image/webp", bytes),
            Err(_) => response(
                404,
                "text/plain; charset=utf-8",
                b"asset not found".to_vec(),
            ),
        },
        Err(message) => response(400, "text/plain; charset=utf-8", message.into_bytes()),
    }
}

fn response(status: u16, content_type: &str, body: Vec<u8>) -> http::Response<Vec<u8>> {
    http::Response::builder()
        .status(status)
        .header(http::header::CONTENT_TYPE, content_type)
        .header(http::header::CACHE_CONTROL, "public, max-age=31536000")
        .body(body)
        .expect("asset protocol response must build")
}

#[cfg(test)]
mod assets_manifest_tests {
    use super::*;
    use nte_core::{ASSETS_PACK_SCHEMA, ASSETS_PACK_SCHEMA_VERSION, AssetsPackAsset};

    fn write_manifest(root: &Path, schema_version: u32) {
        let dir = current_dir(root);
        fs::create_dir_all(&dir).unwrap();
        let manifest = AssetsPackManifest {
            schema: ASSETS_PACK_SCHEMA.to_string(),
            schema_version,
            app_version: "0.1.0".to_string(),
            source_repo: "https://example.invalid/assets".to_string(),
            source_commit: "commit".to_string(),
            format: "webp".to_string(),
            quality: 82,
            file_count: 1,
            assets: vec![AssetsPackAsset {
                asset_ref: "/Game/UI/example.example".to_string(),
                kind: "icon".to_string(),
                source_path: "UI/example.png".to_string(),
                pack_path: "assets/example.webp".to_string(),
                width: 1,
                height: 1,
            }],
        };
        fs::write(
            dir.join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn bundled_manifest_accepts_v2_and_rejects_v1() {
        let temp = tempfile::tempdir().unwrap();
        write_manifest(temp.path(), ASSETS_PACK_SCHEMA_VERSION);
        assert!(read_bundled_manifest(temp.path()).is_ok());

        write_manifest(temp.path(), 1);
        assert!(read_bundled_manifest(temp.path()).is_err());
    }

    #[test]
    fn protocol_serves_only_pack_images() {
        let temp = tempfile::tempdir().unwrap();
        let dir = current_dir(temp.path()).join("assets");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("example.webp"), b"image").unwrap();
        let get = |path: &str| {
            let request = http::Request::get(path).body(Vec::new()).unwrap();
            assets_protocol_response(temp.path(), request)
        };

        let image = get("/assets/example.webp");
        assert_eq!(image.status(), 200);
        assert_eq!(image.headers()[http::header::CONTENT_TYPE], "image/webp");
        assert_eq!(image.body(), b"image");
        assert_eq!(get("/assets/missing.webp").status(), 404);
        assert_eq!(get("/assets/../outside.webp").status(), 400);
        assert_eq!(get("/manifest.json").status(), 400);
    }
}
