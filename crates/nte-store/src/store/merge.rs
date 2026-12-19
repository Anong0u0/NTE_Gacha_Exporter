impl JsonStore {
    fn merge_records(
        &self,
        profile_name: &str,
        incoming: Vec<InternalRecord>,
        incoming_user: Option<UserData>,
        source: (&str, Option<&str>),
        map: &MapData,
    ) -> Result<ImportReport, GuiError> {
        let mut old_records = self.read_records(profile_name)?;
        canonicalize_records_against_map(&mut old_records, map);
        let old_last_run = self.read_last_run(profile_name)?;
        let old_user = self.read_user(profile_name)?;
        let mut user = old_user.clone();
        let replaced = replace_manual_in_game_range(&mut user, &incoming);
        let user_counts = incoming_user
            .clone()
            .map(|incoming| merge_imported_user_data(&mut user, incoming))
            .unwrap_or_default();
        let mut merged = old_records.clone();
        let (inserted, skipped) = merge_record_sets(&mut merged, incoming.clone())?;
        sort_records(&mut merged);
        user = carry_pulls((&old_records, &old_user), &replaced, (&merged, &user), map)?;
        if let Some(mut incoming_user) = incoming_user {
            incoming_user
                .current_pity
                .retain(|pool_kind, _| !old_user.current_pity.contains_key(pool_kind));
            user = carry_pulls((&incoming, &incoming_user), &[], (&merged, &user), map)?;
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

        if let Err(error) = self.write_records(profile_name, &merged).and_then(|()| {
            if user != old_user {
                self.write_user(profile_name, &user)?;
            }
            self.write_last_run(profile_name, &report)?;
            self.touch_profile(profile_name)
        }) {
            let _ = self.write_records(profile_name, &old_records);
            if user != old_user {
                let _ = self.write_user(profile_name, &old_user);
            }
            match old_last_run {
                Some(old) => {
                    let _ = self.write_last_run(profile_name, &old);
                }
                None => {
                    let _ = fs::remove_file(self.last_run_path(profile_name));
                }
            }
            return Err(error);
        }
        Ok(report)
    }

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
