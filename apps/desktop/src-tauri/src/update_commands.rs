use std::process::{Command, Stdio};

use nte_core::{UpdateChannel, UpdateCheckReport, UpdatePackage, UpdateStageReport, UpdateStatus};
use nte_update::{prepare_update_install, update_status};

use crate::AppHandle;
use crate::error::ApiError;
use crate::state::{AppState, with_store};
use crate::{error::api_error, update_service};

pub(crate) fn updater_status(state: &AppState) -> Result<UpdateStatus, ApiError> {
    with_store(state, |store| update_status(store.root(), app_version()))
}

pub(crate) fn updater_check(
    state: &AppState,
    channel: Option<String>,
) -> Result<UpdateCheckReport, ApiError> {
    let requested_channel = update_channel_or_settings(state, channel)?;
    update_service::check_for_update(requested_channel, app_version())
}

pub(crate) fn updater_download_and_stage(
    state: &AppState,
    package: UpdatePackage,
) -> Result<UpdateStageReport, ApiError> {
    let root = with_store(state, |store| Ok(store.root().to_path_buf()))?;
    update_service::download_and_stage_update(&root, package)
}

pub(crate) fn updater_install_staged(
    app: &AppHandle,
    version: String,
    relaunch: Option<bool>,
) -> Result<(), ApiError> {
    let root = with_store(&app.state, |store| Ok(store.root().to_path_buf()))?;
    let plan = prepare_update_install(&root, &version).map_err(api_error)?;
    Command::new(&plan.helper_path)
        .arg("--root")
        .arg(&plan.root)
        .arg("--version")
        .arg(&plan.version)
        .arg("--app-pid")
        .arg(std::process::id().to_string())
        .args(relaunch.unwrap_or(true).then_some("--relaunch"))
        .current_dir(&plan.root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(api_error)?;
    app.exit();
    Ok(())
}

fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn update_channel_or_settings(
    state: &AppState,
    channel: Option<String>,
) -> Result<UpdateChannel, ApiError> {
    if let Some(channel) = channel.filter(|value| !value.trim().is_empty()) {
        return Ok(UpdateChannel::from_settings(&channel));
    }
    with_store(state, |store| {
        Ok(UpdateChannel::from_settings(
            &store.settings()?.update_channel,
        ))
    })
}
