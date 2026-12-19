//! One in-memory session per Vite connection. Only file contents cross this boundary, never host paths.
mod fixtures;

use std::collections::HashMap;
use std::io::{self, BufRead, Write};

use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use nte_core::{
    DashboardSelection, ImportReport, ImportSource, InternalRecord, MapData, PoolKind, Profile,
    ProfileData, RecordFilter, TableImportRequest, UserApplyResult, UserChange, UserData,
    apply_user_change, bundled_map, dashboard_overview, dashboard_selection_detail, list_records,
    pool_kind_detail, preview_table_import, profile_analysis_view, record_filter_options,
    record_position, user_catalog, user_preview,
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    scenario: Option<String>,
    profile: Profile,
    locale: String,
    command: Command,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", rename_all_fields = "camelCase")]
enum Command {
    RenameProfile {
        new_name: String,
    },
    DeleteProfile {},
    DecodeText {
        bytes: String,
    },
    ImportData {
        source: ImportSource,
    },
    ProfileAnalysisView {
        selection: DashboardSelection,
        record_filter: RecordFilter,
    },
    DashboardOverview {},
    PoolKindDetail {
        pool_kind: PoolKind,
    },
    #[serde(alias = "dashboard_scope_detail")]
    DashboardSelectionDetail {
        selection: DashboardSelection,
    },
    #[serde(alias = "record_page")]
    ListRecords {
        filter: RecordFilter,
    },
    RecordPosition {
        filter: RecordFilter,
        record_id: String,
    },
    RecordFilterOptions {},
    UserCatalog {},
    UserPreview {
        change: UserChange,
        last_id: Option<String>,
    },
    UserApply {
        change: UserChange,
    },
    TableImportPreview {
        request: TableImportRequest,
    },
}

#[derive(Default)]
struct Dataset {
    records: Vec<InternalRecord>,
    user: UserData,
    last_run: Option<ImportReport>,
}

#[derive(Default)]
struct Session {
    maps: HashMap<String, MapData>,
    profiles: HashMap<String, Dataset>,
}

impl Session {
    fn invoke(&mut self, request: Request) -> Result<String> {
        let Request {
            profile,
            locale,
            scenario,
            command,
        } = request;
        let scenario = scenario.as_deref();
        let map = match scenario {
            Some(scenario) => match self.maps.entry(locale.clone()) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(fixtures::map(&locale, scenario)?)
                }
            },
            None => bundled_map(&locale)?,
        };
        let dataset = self
            .profiles
            .entry(profile.name.clone())
            .or_insert_with(|| fixtures::dataset(scenario, &profile.name));
        let today = fixtures::today(scenario);
        let data = ProfileData {
            records: &dataset.records,
            user: &dataset.user,
            today: &today,
        };
        match command {
            Command::RenameProfile { new_name } => {
                let data = self
                    .profiles
                    .remove(&profile.name)
                    .expect("current profile");
                self.profiles.insert(new_name, data);
                reply(())
            }
            Command::DeleteProfile {} => {
                self.profiles.remove(&profile.name);
                reply(())
            }
            Command::DecodeText { bytes } => reply(nte_core::decode_text(STANDARD.decode(bytes)?)),
            Command::ImportData { source } => {
                ensure!(
                    source.path.is_none(),
                    "Browser imports require file contents"
                );
                let Some((document, kind)) = nte_capture::import_document(&source.text, &locale)?
                else {
                    return reply(());
                };
                let imported = nte_store::merge_public_document(
                    &profile.name,
                    data,
                    map,
                    &document,
                    (kind, None),
                )?;
                dataset.records = imported.records;
                dataset.user = imported.user;
                dataset.last_run = Some(imported.report);
                reply(&dataset.last_run)
            }
            Command::ProfileAnalysisView {
                selection,
                record_filter,
            } => reply(profile_analysis_view(
                profile,
                dataset.last_run.clone(),
                data,
                map,
                &selection,
                &record_filter,
            )?),
            Command::DashboardOverview {} => reply(dashboard_overview(
                profile,
                dataset.last_run.clone(),
                data,
                map,
            )?),
            Command::PoolKindDetail { pool_kind } => reply(pool_kind_detail(data, map, pool_kind)?),
            Command::DashboardSelectionDetail { selection } => {
                reply(dashboard_selection_detail(data, map, &selection)?)
            }
            Command::ListRecords { filter } => reply(list_records(data, map, &filter)?),
            Command::RecordPosition { filter, record_id } => {
                reply(record_position(data, map, &filter, &record_id)?)
            }
            Command::RecordFilterOptions {} => reply(record_filter_options(data, map)?),
            Command::UserCatalog {} => reply(user_catalog(data, map)?),
            Command::UserPreview { change, last_id } => {
                reply(user_preview(data, map, &change, last_id.as_deref())?)
            }
            Command::UserApply { change } => {
                let applied = apply_user_change(data, map, &change)?;
                dataset.user = applied.user;
                reply(UserApplyResult {
                    undo: applied.undo,
                    focus: applied.focus,
                })
            }
            Command::TableImportPreview { request } => {
                ensure!(
                    request.path.is_none(),
                    "Browser imports require file contents"
                );
                reply(preview_table_import(data, map, &request)?)
            }
        }
    }
}

fn reply(value: impl Serialize) -> Result<String> {
    Ok(serde_json::to_string(&Ok::<_, String>(value))?)
}

fn main() -> Result<()> {
    let mut session = Session::default();
    let mut output = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        let result = serde_json::from_str(&line)
            .map_err(Into::into)
            .and_then(|request| session.invoke(request));
        let response = match result {
            Ok(response) => response,
            Err(error) => serde_json::to_string(&Err::<(), _>(error.to_string()))?,
        };
        writeln!(output, "{response}")?;
    }
    Ok(())
}
