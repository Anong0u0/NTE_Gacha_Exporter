pub struct ImportedProfile {
    pub records: Vec<InternalRecord>,
    pub user: UserData,
    pub report: ImportReport,
}

pub fn merge_public_document(
    profile_name: &str,
    data: ProfileData<'_>,
    map: &MapData,
    document_text: &str,
    source: (&str, Option<&str>),
) -> Result<ImportedProfile, GuiError> {
    let document = parse_public_document(document_text, map)?;
    let incoming = document.records;
    let incoming_user = document.user;
    validate_records_against_map(&incoming, map)?;
    let mut user = data.user.clone();
    let replaced = replace_manual_in_game_range(&mut user, &incoming);
    let user_counts = incoming_user
        .clone()
        .map(|incoming| merge_imported_user_data(&mut user, incoming))
        .unwrap_or_default();
    let mut merged = data.records.to_vec();
    let (inserted, skipped) = merge_record_sets(&mut merged, &incoming)?;
    sort_records(&mut merged);
    user = carry_user_pulls(
        data,
        &replaced,
        ProfileData {
            records: &merged,
            user: &user,
            ..data
        },
        map,
    )?;
    if let Some(mut incoming_user) = incoming_user {
        incoming_user
            .current_pity
            .retain(|pool_kind, _| !data.user.current_pity.contains_key(pool_kind));
        user = carry_user_pulls(
            ProfileData {
                records: &incoming,
                user: &incoming_user,
                ..data
            },
            &[],
            ProfileData {
                records: &merged,
                user: &user,
                ..data
            },
            map,
        )?;
    }

    let report = ImportReport {
        profile_name: profile_name.to_string(),
        source_kind: source.0.to_string(),
        source_path: source.1.map(str::to_string),
        records_seen: inserted + skipped,
        records_inserted: inserted,
        records_skipped: skipped,
        manual_added: user_counts.manual_added,
        manual_replaced: replaced.len() as u64,
        user_entries_added: user_counts.entries_added,
        completed_at: now_stamp(),
    };

    normalize_records(&mut merged);
    Ok(ImportedProfile {
        records: merged,
        user,
        report,
    })
}

impl JsonStore {
    fn profile_for_api(&self, profile_name: &str) -> Result<Profile, GuiError> {
        let profile_name = validate_profile_name(profile_name)?;
        let active_profile = self.read_settings()?.active_profile;
        let profile = self.read_profile(&profile_name)?;
        Ok(Profile {
            active: profile.name == active_profile,
            name: profile.name,
            created_at: profile.created_at,
            updated_at: profile.updated_at,
        })
    }

    fn ensure_profile_absent(&self, name: &str) -> Result<(), GuiError> {
        let lower = name.to_ascii_lowercase();
        for profile in self.list_profiles()? {
            if profile.name.to_ascii_lowercase() == lower {
                return Err(GuiError::InvalidProfile(format!(
                    "profile already exists: {name}"
                )));
            }
        }
        Ok(())
    }
}
