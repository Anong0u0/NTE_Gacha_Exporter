impl JsonStore {
    fn read_backup_snapshot(&self, path: &Path) -> Result<BackupSnapshot, GuiError> {
        let snapshot = Self::parse_backup_snapshot(fs::File::open(path)?)?;
        self.check_profile_names(snapshot.profiles.iter().map(|p| p.profile.name.as_str()))?;
        Ok(snapshot)
    }

    fn parse_backup_snapshot(file: fs::File) -> Result<BackupSnapshot, GuiError> {
        let mut zip = ZipArchive::new(file)?;
        let manifest: BackupManifest = read_zip_json(&mut zip, "manifest.json")?;
        if manifest.schema != "nte-gacha-exporter-data-backup" || manifest.schema_version != 1 {
            return Err(GuiError::InvalidBackup(
                "manifest schema must be nte-gacha-exporter-data-backup v1".to_string(),
            ));
        }
        let mut files = manifest.files;
        files.insert("manifest.json".to_owned());
        let dirs = backup_profile_dirs(&files)?;
        let entry_names = backup_entry_names(&mut zip)?;
        if let Some(name) = entry_names.difference(&files).next() {
            return Err(GuiError::InvalidBackup(format!(
                "backup entry not listed in manifest: {name}"
            )));
        }
        if let Some(name) = files.difference(&entry_names).next() {
            return Err(GuiError::InvalidBackup(format!(
                "manifest file missing from zip: {name}"
            )));
        }
        let mut settings: DiskSettings = read_zip_json(&mut zip, "settings.json")?;
        settings.active_profile = normalize_profile_name(&settings.active_profile)?;
        validate_locale(&settings.locale)?;
        settings.ui_locale =
            normalize_ui_locale_or_default(&settings.ui_locale, DEFAULT_UI_LOCALE)?;
        validate_update_channel(&settings.update_channel)?;
        if let Some(skipped_update_version) = settings.skipped_update_version.as_deref() {
            validate_update_version(skipped_update_version)?;
        }
        if settings.capture_full_update_enabled {
            settings.capture_auto_page_enabled = true;
        }
        if !settings.capture_auto_page_enabled {
            settings.capture_full_update_enabled = false;
        }

        let mut profiles = Vec::new();
        for dir in dirs {
            let profile_path = format!("profiles/{dir}/profile.json");
            let records_path = format!("profiles/{dir}/records.json");
            let mut profile: DiskProfile = read_zip_json(&mut zip, &profile_path)?;
            profile.name = normalize_profile_name(&profile.name)?;
            if profile.name != normalize_profile_name(dir)? {
                return Err(GuiError::InvalidBackup(format!(
                    "profile path/name mismatch: {dir}"
                )));
            }
            let map = bundled_map(&settings.locale)?;
            let mut records =
                migrate_disk_records(read_zip_json::<DiskRecords>(&mut zip, &records_path)?, map)?;
            map.validate_record_pools(&records.records)?;
            canonicalize_items(&mut records.records, map);
            let last_run_path = format!("profiles/{dir}/last-run.json");
            let last_run = if files.contains(&last_run_path) {
                Some(read_zip_json::<DiskLastRun>(&mut zip, &last_run_path)?.report)
            } else {
                None
            };
            let user_path = format!("profiles/{dir}/user.json");
            let user = if files.contains(&user_path) {
                Some(disk_user_data(&read_zip_text(&mut zip, &user_path)?)?)
            } else {
                None
            };
            profiles.push(SnapshotProfile {
                profile,
                records: records.records,
                last_run,
                user,
            });
        }
        if !profiles
            .iter()
            .any(|p| p.profile.name == settings.active_profile)
        {
            return Err(GuiError::InvalidBackup(format!(
                "active profile not found in snapshot: {}",
                settings.active_profile
            )));
        }
        Ok(BackupSnapshot { settings, profiles })
    }

    fn apply_backup_snapshot(
        &self,
        mut snapshot: BackupSnapshot,
        source_path: &str,
    ) -> Result<RestoreReport, GuiError> {
        let mut changes = Changes::default();
        let mut profiles_created = 0_u64;
        let mut profiles_merged = 0_u64;
        let mut records_seen = 0_u64;
        let mut records_inserted = 0_u64;
        let mut records_skipped = 0_u64;
        let mut user_counts = UserMergeCounts::default();
        let completed_at = now_stamp();
        let map = bundled_map(&snapshot.settings.locale)?;
        let local_locale = self.read_settings()?.locale;

        for mut snapshot_profile in snapshot.profiles {
            let snapshot_name = &snapshot_profile.profile.name;
            records_seen += snapshot_profile.records.len() as u64;
            let existing = self.find_profile(snapshot_name)?;
            let exists = existing.is_some();
            let target_name = existing.unwrap_or_else(|| snapshot_name.clone());
            if *snapshot_name == snapshot.settings.active_profile {
                snapshot.settings.active_profile = target_name.clone();
            }
            if exists {
                profiles_merged += 1;
                let mut records = self.read_records(&target_name, &local_locale)?;
                let merged = self.records_for_merge(&mut records);
                canonicalize_items(merged, map);
                let (inserted, skipped) = merge_record_sets(
                    merged,
                    &mut snapshot_profile.records,
                    snapshot_profile.user.as_mut(),
                )?;
                records_inserted += inserted;
                records_skipped += skipped;
                sort_records(merged);
                if let Some(backup_user) = snapshot_profile.user {
                    let mut user = self.read_user(&target_name)?;
                    user_counts += restore_user_data(&mut user, backup_user.clone());
                    let backup = (snapshot_profile.records.as_slice(), &backup_user);
                    user = carry_pulls(backup, (merged, &user), map)?;
                    changes.user(self.user_path(&target_name), &user)?;
                }
                normalize_records(merged);
                changes.records(self.records_path(&target_name), std::mem::take(merged))?;
            } else {
                profiles_created += 1;
                changes.json(self.profile_path(&target_name), &snapshot_profile.profile)?;
                records_inserted += snapshot_profile.records.len() as u64;
                normalize_records(&mut snapshot_profile.records);
                changes.records(self.records_path(&target_name), snapshot_profile.records)?;
                if let Some(backup_user) = snapshot_profile.user {
                    let mut user = UserData::default();
                    user_counts += restore_user_data(&mut user, backup_user);
                    changes.user(self.user_path(&target_name), &user)?;
                }
            }
            if let Some(report) = snapshot_profile.last_run.as_ref() {
                changes.json(
                    self.last_run_path(&target_name),
                    &DiskLastRun {
                        schema_version: 1,
                        report,
                    },
                )?;
            }
        }
        changes.json(self.settings_path(), &snapshot.settings)?;
        self.commit_changes(changes)?;
        Ok(RestoreReport {
            warnings: Vec::new(),
            source_path: source_path.to_string(),
            profiles_seen: profiles_created + profiles_merged,
            profiles_created,
            profiles_merged,
            records_seen,
            records_inserted,
            records_skipped,
            manual_added: user_counts.manual_added,
            user_entries_added: user_counts.entries_added,
            settings_restored: true,
            completed_at,
        })
    }
}
