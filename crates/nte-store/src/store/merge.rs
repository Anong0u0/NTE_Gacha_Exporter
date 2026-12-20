pub struct ImportedProfile {
    pub records: Vec<InternalRecord>,
    pub user: UserData,
    pub report: ImportReport,
}

pub fn merge_document(
    profile_name: &str,
    data: ProfileData<'_>,
    map: &MapData,
    input: RecordInput<'_>,
    source: (&str, Option<&str>),
) -> Result<ImportedProfile, GuiError> {
    let mut document = match input {
        RecordInput::PublicJson(text) => parse_public_document(text, map)?,
        RecordInput::Capture(records) => PublicDocument::from_capture(records, map)?,
    };
    let mut incoming = document.records;
    map.validate_record_pools(&incoming)?;
    let mut user = data.user.clone();
    let (mut merged, inserted, skipped) = if data.records.is_empty() {
        let inserted = incoming.len() as u64;
        (std::mem::take(&mut incoming), inserted, 0)
    } else {
        let mut merged = data.records.to_vec();
        let (inserted, skipped) =
            merge_record_sets(&mut merged, &mut incoming, document.user.as_mut())?;
        (merged, inserted, skipped)
    };
    sort_records(&mut merged);
    let incoming_pity = document
        .user
        .as_ref()
        .filter(|imported| {
            !data.records.is_empty() && {
                imported
                    .current_pity
                    .keys()
                    .any(|kind| !user.current_pity.contains_key(kind))
            }
        })
        .cloned();

    let user_counts = document
        .user
        .map(|incoming| merge_imported_user_data(&mut user, incoming))
        .unwrap_or_default();

    if !data.user.current_pity.is_empty() {
        user = carry_user_pulls(
            data,
            ProfileData {
                records: &merged,
                user: &user,
                ..data
            },
            map,
        )?;
    }
    if let Some(mut incoming_user) = incoming_pity {
        incoming_user
            .current_pity
            .retain(|pool_kind, _| !data.user.current_pity.contains_key(pool_kind));
        user = carry_user_pulls(
            ProfileData {
                records: &incoming,
                user: &incoming_user,
                ..data
            },
            ProfileData {
                records: &merged,
                user: &user,
                ..data
            },
            map,
        )?;
    }

    normalize_records(&mut merged);
    let matches = manual_matches(ProfileData { records: &merged, user: &user, ..data }, map);
    let report = ImportReport {
        warnings: Vec::new(),
        profile_name: profile_name.to_string(),
        source_kind: source.0.to_string(),
        source_path: source.1.map(str::to_string),
        records_seen: inserted + skipped,
        records_inserted: inserted,
        records_skipped: skipped,
        manual_added: user_counts.manual_added,
        manual_matched: matches.by_game.len() as u64,
        manual_ambiguous: matches.ambiguous as u64,
        manual_kept: (user.manual.len() - matches.by_game.len() - matches.ambiguous) as u64,
        user_entries_added: user_counts.entries_added,
        completed_at: now_stamp(),
    };

    Ok(ImportedProfile {
        records: merged,
        user,
        report,
    })
}

impl JsonStore {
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
