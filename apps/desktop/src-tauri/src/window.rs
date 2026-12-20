use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Arc;

use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
#[cfg(windows)]
use wry::{MemoryUsageLevel, WebViewExtWindows};

use crate::{assets_commands, frontend, instance::InstanceGuard, ipc, state::AppState};

#[cfg(windows)]
pub(crate) const WINDOW_CLASS: &str = "Tauri Window";

enum WindowAction {
    Exit,
    Wake,
    Reply(String),
    Dialog(ipc::Dialog),
    #[cfg(windows)]
    WebViewFocused(bool),
    #[cfg(feature = "agent-smoke")]
    Eval(String, std::sync::mpsc::Sender<String>),
}

#[derive(Clone)]
pub(crate) struct AppHandle {
    pub state: Arc<AppState>,
    proxy: EventLoopProxy<WindowAction>,
}

impl AppHandle {
    pub fn exit(&self) {
        let _ = self.proxy.send_event(WindowAction::Exit);
    }

    pub fn wake(&self) {
        let _ = self.proxy.send_event(WindowAction::Wake);
    }

    pub fn reply(&self, message: String) {
        let _ = self.proxy.send_event(WindowAction::Reply(message));
    }

    pub fn dialog(&self, dialog: ipc::Dialog) {
        let _ = self.proxy.send_event(WindowAction::Dialog(dialog));
    }

    #[cfg(feature = "agent-smoke")]
    pub fn eval(&self, script: String, tx: std::sync::mpsc::Sender<String>) -> Result<(), String> {
        self.proxy
            .send_event(WindowAction::Eval(script, tx))
            .map_err(|_| "main webview closed".to_string())
    }
}

fn main_window() -> WindowBuilder {
    let builder = WindowBuilder::new()
        .with_title("NTE Gacha Exporter")
        .with_inner_size(LogicalSize::new(1130, 810))
        .with_min_inner_size(LogicalSize::new(800, 600));
    #[cfg(windows)]
    let builder = {
        use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows};
        // Request the embedded image at its native size so Windows only scales it once.
        let icon = tao::window::Icon::from_resource(32512, Some((256, 256).into()))
            .expect("embedded icon");
        builder
            .with_window_classname(WINDOW_CLASS)
            .with_window_icon(Some(icon))
    };
    builder
}

// Keyboard focus moves into the WebView2 child, outside Tao's parent window.
#[cfg(windows)]
fn track_webview_focus(
    webview: &wry::WebView,
    proxy: EventLoopProxy<WindowAction>,
) -> windows::core::Result<()> {
    use webview2_com::FocusChangedEventHandler;

    let handler = |focused| {
        let proxy = proxy.clone();
        FocusChangedEventHandler::create(Box::new(move |_, _| {
            let _ = proxy.send_event(WindowAction::WebViewFocused(focused));
            Ok(())
        }))
    };
    let controller = webview.controller();
    let mut token = 0;
    // The handlers live with the controller and only hold an event loop proxy.
    unsafe {
        controller.add_GotFocus(&handler(true), &mut token)?;
        controller.add_LostFocus(&handler(false), &mut token)
    }
}

pub(crate) fn run(root: PathBuf, state: AppState, instance: InstanceGuard) {
    let events = EventLoopBuilder::<WindowAction>::with_user_event().build();
    let state = Arc::new(state);
    let app = AppHandle {
        state: state.clone(),
        proxy: events.create_proxy(),
    };
    let window = main_window()
        .build(&events)
        .expect("failed to open main window");
    // Keep the existing WebView2 user data and origin across upgrades.
    let profile = std::env::var_os("LOCALAPPDATA")
        .map(|dir| PathBuf::from(dir).join("dev.nte-gacha-exporter.desktop"));
    let mut context = wry::WebContext::new(profile);
    #[cfg(feature = "agent-smoke")]
    crate::agent_smoke::maybe_start(app.clone());
    #[cfg(windows)]
    let asset_directory = assets_commands::current_dir(&root).join("assets");
    let builder = wry::WebViewBuilder::new_with_web_context(&mut context)
        .with_url(frontend::URL)
        .with_navigation_handler(|url| frontend::can_navigate(&url))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_ipc_handler(move |request| ipc::handle(&app, request))
        .with_custom_protocol("nteasset".into(), move |_, request| {
            assets_commands::assets_protocol_response(&root, request).map(Cow::Owned)
        });
    #[cfg(not(debug_assertions))]
    let builder = builder.with_custom_protocol("tauri".into(), |_, request| {
        frontend::asset(request.uri().path()).map(Cow::Owned)
    });
    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().expect("main window container"))
    };
    #[cfg(not(target_os = "linux"))]
    let webview = builder.build(&window);
    let webview = webview.expect("failed to create desktop webview");
    #[cfg(windows)]
    {
        assets_commands::map_asset_directory(&webview, &asset_directory, &state);
        let _ = track_webview_focus(&webview, events.create_proxy());
    }

    events.run(move |event, _, flow| {
        let _keep_alive = (&webview, &context, &instance);
        match event {
            Event::NewEvents(StartCause::Init) => *flow = ControlFlow::Wait,
            #[cfg(windows)]
            Event::UserEvent(WindowAction::WebViewFocused(false)) => {
                // Short switches to the game or a file dialog should keep decoded images.
                use std::time::{Duration, Instant};
                *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_secs(5));
            }
            #[cfg(windows)]
            Event::UserEvent(WindowAction::WebViewFocused(true)) => {
                *flow = ControlFlow::Wait;
                let _ = webview.set_memory_usage_level(MemoryUsageLevel::Normal);
            }
            #[cfg(windows)]
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                *flow = ControlFlow::Wait;
                let _ = webview.set_memory_usage_level(MemoryUsageLevel::Low);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            }
            | Event::UserEvent(WindowAction::Exit) => {
                state.shutdown();
                *flow = ControlFlow::Exit;
            }
            Event::UserEvent(WindowAction::Wake) => {
                window.set_visible(true);
                window.set_minimized(false);
                window.set_focus();
            }
            Event::UserEvent(WindowAction::Reply(message)) => ipc::deliver(&webview, &message),
            Event::UserEvent(WindowAction::Dialog(dialog)) => dialog.show(&window),
            #[cfg(feature = "agent-smoke")]
            Event::UserEvent(WindowAction::Eval(script, tx)) => {
                let _ = webview.evaluate_script_with_callback(&script, move |value| {
                    let _ = tx.send(value);
                });
            }
            _ => {}
        }
    })
}
