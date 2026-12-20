use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{AppHandle, Reply, api_error, dashboard, encode};
use crate::error::ApiError;
use crate::{
    admin, assets_commands, capture, diagnostic, store_commands as store,
    system_commands as system, update_commands as update, windivert_commands as windivert,
};

struct Arguments(Value);

impl Arguments {
    fn take<T: DeserializeOwned>(&mut self, name: &str) -> Result<T, ApiError> {
        let value = self.0.get_mut(name).map(Value::take).unwrap_or_default();
        serde_json::from_value(value).map_err(api_error)
    }
}

pub(super) fn dispatch(app: &AppHandle, command: &str, args: Value) -> Reply {
    let state = app.state.as_ref();
    let mut args = Arguments(args);
    match command {
        "get_settings" => encode(store::get_settings(state)?),
        "update_settings" => encode(store::update_settings(state, args.take("patch")?)?),
        "list_profiles" => encode(store::list_profiles(state)?),
        "create_profile" => encode(store::create_profile(state, args.take("name")?)?),
        "set_active_profile" => {
            encode(store::set_active_profile(state, args.take("profileName")?)?)
        }
        "rename_profile" => encode(store::rename_profile(
            state,
            args.take("oldName")?,
            args.take("newName")?,
        )?),
        "delete_profile" => encode(store::delete_profile(state, args.take("profileName")?)?),
        "import_data" => encode(store::import_data(
            state,
            args.take("profileName")?,
            args.take("source")?,
            args.take("locale")?,
        )?),
        "profile_analysis_view" => encode(dashboard::ProfileScreen(store::profile_analysis_view(
            state,
            args.take("profileName")?,
            args.take("selection")?,
            args.take("recordFilter")?,
            args.take("locale")?,
        )?)),
        "dashboard_overview" => encode(store::dashboard_overview(
            state,
            args.take("profileName")?,
            args.take("locale")?,
        )?),
        "pool_kind_detail" => encode(store::pool_kind_detail(
            state,
            args.take("profileName")?,
            args.take("poolKind")?,
            args.take("locale")?,
        )?),
        "dashboard_selection_detail" => encode(store::dashboard_selection_detail(
            state,
            args.take("profileName")?,
            args.take("selection")?,
            args.take("locale")?,
        )?),
        "dashboard_scope_detail" => encode(dashboard::Selection(store::dashboard_scope_detail(
            state,
            args.take("profileName")?,
            args.take("selection")?,
            args.take("locale")?,
        )?)),
        "list_records" => encode(store::list_records(
            state,
            args.take("profileName")?,
            args.take("filter")?,
            args.take("locale")?,
        )?),
        "record_page" => encode(dashboard::Page(store::record_page(
            state,
            args.take("profileName")?,
            args.take("filter")?,
            args.take("locale")?,
        )?)),
        "record_position" => encode(store::record_position(
            state,
            args.take("profileName")?,
            args.take("filter")?,
            args.take("recordId")?,
            args.take("locale")?,
        )?),
        "record_filter_options" => encode(store::record_filter_options(
            state,
            args.take("profileName")?,
            args.take("locale")?,
        )?),
        "export_public_json" => encode(store::export_public_json(
            state,
            args.take("profileName")?,
            args.take("path")?,
            args.take("locale")?,
        )?),
        "export_csv" => encode(store::export_csv(
            state,
            args.take("profileName")?,
            args.take("path")?,
            args.take("locale")?,
        )?),
        "user_catalog" => encode(store::user_catalog(
            state,
            args.take("profileName")?,
            args.take("locale")?,
        )?),
        "user_preview" => encode(store::user_preview(
            state,
            args.take("profileName")?,
            args.take("change")?,
            args.take("lastId")?,
            args.take("locale")?,
        )?),
        "user_apply" => encode(store::user_apply(
            state,
            args.take("profileName")?,
            args.take("change")?,
            args.take("locale")?,
        )?),
        "table_import_preview" => encode(store::table_import_preview(
            state,
            args.take("profileName")?,
            args.take("request")?,
            args.take("locale")?,
        )?),
        "create_backup" => encode(store::create_backup(state, args.take("path")?)?),
        "restore_backup" => encode(store::restore_backup(state, args.take("path")?)?),
        "updater_status" => encode(update::updater_status(state)?),
        "updater_check" => encode(update::updater_check(state, args.take("channel")?)?),
        "updater_download_and_stage" => encode(update::updater_download_and_stage(
            state,
            args.take("package")?,
        )?),
        "updater_install_staged" => encode(update::updater_install_staged(
            app,
            args.take("version")?,
            args.take("relaunch")?,
        )?),
        "asset_urls" => encode(assets_commands::asset_urls(state)?),
        "windivert_status" => encode(windivert::windivert_status(args.take("checkLoad")?)?),
        "windivert_install" => encode(windivert::windivert_install()?),
        "maps_list" => encode(system::maps_list()),
        "ui_locale_list" => encode(system::ui_locale_list()),
        "system_locale" => encode(system::system_locale()),
        "open_about_link" => encode(system::open_about_link(args.take("target")?)?),
        "doctor_run" => encode(system::doctor_run()?),
        "request_admin_capture_start" => encode(admin::request_admin_capture_start(
            app,
            args.take("profileName")?,
            args.take("locale")?,
            args.take("mode")?,
            args.take("options")?,
        )?),
        "request_admin_diagnostic_start" => encode(admin::request_admin_diagnostic_start(
            app,
            args.take("durationSeconds")?,
            args.take("mode")?,
        )?),
        "take_pending_admin_capture" => encode(admin::take_pending_admin_capture(state)?),
        "take_pending_admin_diagnostic" => encode(admin::take_pending_admin_diagnostic(state)?),
        "capture_start" => encode(capture::capture_start(
            app,
            args.take("profileName")?,
            args.take("locale")?,
            args.take("mode")?,
            args.take("options")?,
        )?),
        "capture_status" => encode(capture::capture_status(state, args.take("sessionId")?)?),
        "capture_stop" => encode(capture::capture_stop(state, args.take("sessionId")?)?),
        "diagnostic_start" => encode(diagnostic::diagnostic_start(
            state,
            args.take("durationSeconds")?,
            args.take("mode")?,
        )?),
        "diagnostic_status" => encode(diagnostic::diagnostic_status(
            state,
            args.take("sessionId")?,
        )?),
        "diagnostic_cancel" => encode(diagnostic::diagnostic_cancel(
            state,
            args.take("sessionId")?,
        )?),
        _ => Err(api_error(format!("unknown command {command}"))),
    }
}
