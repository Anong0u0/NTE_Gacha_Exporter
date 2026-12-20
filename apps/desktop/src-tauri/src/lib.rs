mod admin;
#[cfg(feature = "agent-smoke")]
mod agent_smoke;
mod assets_commands;
mod capture;
mod diagnostic;
mod error;
mod frontend;
mod instance;
mod ipc;
mod lifecycle;
mod state;
mod store_commands;
mod system_commands;
mod update_commands;
mod update_service;
mod windivert_commands;
mod window;

use nte_store::JsonStore;

use crate::admin::{pending_admin_capture_from_args, pending_admin_diagnostic_from_args};
use crate::state::{AppState, portable_root};
use crate::window::AppHandle;

pub fn run() {
    let pending_admin_capture = pending_admin_capture_from_args()
        .unwrap_or_else(|error| panic!("failed to read pending admin capture: {error:?}"));
    let pending_admin_diagnostic = pending_admin_diagnostic_from_args()
        .unwrap_or_else(|error| panic!("failed to read pending admin diagnostic: {error:?}"));
    let root =
        portable_root().unwrap_or_else(|error| panic!("failed to resolve portable root: {error}"));
    let admin_handoff = pending_admin_capture.is_some() || pending_admin_diagnostic.is_some();
    let instance = match instance::acquire(&root, admin_handoff)
        .unwrap_or_else(|error| panic!("failed to acquire application instance: {error:#}"))
    {
        instance::AcquireResult::Primary(guard) => guard,
        instance::AcquireResult::Existing => return,
    };
    let _ = nte_update::cleanup_update_artifacts_after_success(&root);
    let store = JsonStore::open_with_defaults(root.clone(), system_commands::store_defaults())
        .expect("failed to open JSON store");
    let state = AppState::new(store, pending_admin_capture, pending_admin_diagnostic);
    window::run(root, state, instance);
}
