mod commands;
mod dashboard;
mod dialog;

use http::Request;

use crate::error::{ApiError, api_error};
use crate::{AppHandle, frontend};
pub(super) use dialog::Dialog;

type Reply = Result<String, ApiError>;

fn encode(value: impl serde::Serialize) -> Reply {
    serde_json::to_string(&value).map_err(api_error)
}

fn respond(app: &AppHandle, id: u64, result: Reply) {
    let ok = result.is_ok();
    let json = result.unwrap_or_else(|error| serde_json::to_string(&error).unwrap());
    app.reply(format!("[{id},{ok},{json}]"));
}

#[cfg(windows)]
pub fn deliver(webview: &wry::WebView, message: &str) {
    use windows::core::HSTRING;
    use wry::WebViewExtWindows;
    // Called by the window event loop on the WebView2 thread.
    let _ = unsafe {
        webview
            .webview()
            .PostWebMessageAsString(&HSTRING::from(message))
    };
}

#[cfg(not(windows))]
pub fn deliver(webview: &wry::WebView, message: &str) {
    let quoted = serde_json::to_string(message).unwrap();
    let _ = webview.evaluate_script(&format!("window.__NTE_REPLY__({quoted})"));
}

// Keep the request ID separate so that malformed arguments still receive an error.
fn parse(request: &Request<String>) -> Option<(u64, &str, &str)> {
    if !frontend::can_navigate(&request.uri().to_string()) {
        return None;
    }
    let (id, payload) = request.body().split_once('\n')?;
    let (command, args) = payload.split_once('\n')?;
    Some((id.parse().ok()?, command, args))
}

pub fn handle(app: &AppHandle, request: Request<String>) {
    let Some((id, command, body)) = parse(&request) else {
        return;
    };
    if matches!(command, "open_file" | "save_file") {
        return dialog::request(app, command, body, id);
    }
    let args = match serde_json::from_str(body) {
        Ok(args) => args,
        Err(error) => return respond(app, id, Err(api_error(error))),
    };
    if matches!(
        command,
        "updater_check" | "updater_download_and_stage" | "windivert_install"
    ) {
        let app = app.clone();
        let command = command.to_owned();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(|| commands::dispatch(&app, &command, args))
                .unwrap_or_else(|_| Err(api_error("background task failed")));
            respond(&app, id, result);
        });
    } else {
        respond(app, id, commands::dispatch(app, command, args));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_application_origin_can_invoke_commands() {
        let message = |url: String| {
            Request::builder()
                .uri(url)
                .body("34\nget_settings\n{}".to_string())
                .unwrap()
        };
        let app = message(format!("{}/", frontend::ORIGIN));
        assert_eq!(parse(&app), Some((34, "get_settings", "{}")));
        let foreign = message(format!("{}.example.com/", frontend::ORIGIN));
        assert!(parse(&foreign).is_none());
        assert!(parse(&message("/".to_string())).is_none());
    }
}
