impl DiskProfile {
    fn into_api(self, active_profile: &str) -> Profile {
        Profile {
            active: self.name == active_profile,
            name: self.name,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

impl JsonStore {
    pub fn open(root: impl AsRef<Path>) -> Result<Self, GuiError> {
        Self::open_with_defaults(root, StoreDefaults::default())
    }

    pub fn open_with_defaults(
        root: impl AsRef<Path>,
        defaults: StoreDefaults,
    ) -> Result<Self, GuiError> {
        let store = Self {
            root: root.as_ref().to_path_buf(),
            last_records: Mutex::default(),
            table_importer: Mutex::default(),
        };
        store.recover_pending()?;
        store.bootstrap(&defaults)?;
        Ok(store)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn settings(&self) -> Result<Settings, GuiError> {
        let settings = self.read_settings()?;
        Ok(Settings {
            active_profile: settings.active_profile,
            locale: settings.locale,
            ui_locale: settings.ui_locale,
            update_channel: settings.update_channel,
            check_updates_on_startup: settings.check_updates_on_startup,
            skipped_update_version: settings.skipped_update_version,
            capture_auto_page_enabled: settings.capture_auto_page_enabled,
            capture_full_update_enabled: settings.capture_full_update_enabled,
            capture_windivert_backend_enabled: settings.capture_windivert_backend_enabled,
        })
    }

    pub fn update_settings(&self, patch: SettingsPatch) -> Result<Settings, GuiError> {
        let mut settings = self.read_settings()?;
        if let Some(active_profile) = patch.active_profile {
            let active_profile = normalize_profile_name(&active_profile)?;
            self.read_profile(&active_profile)?;
            settings.active_profile = active_profile;
        }
        if let Some(locale) = patch.locale {
            validate_locale(&locale)?;
            settings.locale = locale;
        }
        if let Some(ui_locale) = patch.ui_locale {
            settings.ui_locale = validate_ui_locale(&ui_locale)?;
        }
        if let Some(update_channel) = patch.update_channel {
            settings.update_channel = validate_update_channel(&update_channel)?;
        }
        if let Some(check_updates_on_startup) = patch.check_updates_on_startup {
            settings.check_updates_on_startup = check_updates_on_startup;
        }
        if let Some(skipped_update_version) = patch.skipped_update_version {
            settings.skipped_update_version =
                Some(validate_update_version(&skipped_update_version)?);
        }
        if let Some(capture_auto_page_enabled) = patch.capture_auto_page_enabled {
            settings.capture_auto_page_enabled = capture_auto_page_enabled;
            if !capture_auto_page_enabled {
                settings.capture_full_update_enabled = false;
            }
        }
        if let Some(capture_full_update_enabled) = patch.capture_full_update_enabled {
            settings.capture_full_update_enabled = capture_full_update_enabled;
            if capture_full_update_enabled {
                settings.capture_auto_page_enabled = true;
            }
        }
        if let Some(capture_windivert_backend_enabled) = patch.capture_windivert_backend_enabled {
            settings.capture_windivert_backend_enabled = capture_windivert_backend_enabled;
        }
        self.write_settings(&settings)?;
        self.settings()
    }

    pub fn list_profiles(&self) -> Result<Vec<Profile>, GuiError> {
        self.profiles_with_active(&self.read_settings()?.active_profile)
    }

    fn profiles_with_active(&self, active_profile: &str) -> Result<Vec<Profile>, GuiError> {
        let profiles_dir = self.profiles_dir();
        let mut profiles = Vec::new();
        if profiles_dir.exists() {
            for entry in fs::read_dir(profiles_dir)? {
                let entry = entry?;
                if !entry.file_type()?.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                profiles.push(self.read_profile(&name)?.into_api(active_profile));
            }
        }
        profiles.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(profiles)
    }

    pub fn create_profile(&self, name: &str) -> Result<Profile, GuiError> {
        let name = normalize_profile_name(name)?;
        self.ensure_profile_available(&name, None)?;
        let now = now_stamp();

        let profile = DiskProfile {
            schema_version: 1,
            name: name.clone(),
            created_at: now.clone(),
            updated_at: now,
        };
        let mut changes = Changes::default();
        changes.json(self.profile_path(&name), &profile)?;
        changes.records(self.records_path(&name), Vec::new())?;
        self.commit_changes(changes)?;
        Ok(Profile {
            name,
            created_at: profile.created_at,
            updated_at: profile.updated_at,
            active: false,
        })
    }

    pub fn set_active_profile(&self, name: &str) -> Result<Settings, GuiError> {
        self.update_settings(SettingsPatch {
            active_profile: Some(name.to_string()),
            ..SettingsPatch::default()
        })
    }

    pub fn rename_profile(&self, old_name: &str, new_name: &str) -> Result<Profile, GuiError> {
        let old_name = normalize_profile_name(old_name)?;
        let new_name = normalize_profile_name(new_name)?;
        if old_name == new_name {
            let active = self.read_settings()?.active_profile;
            return Ok(self.read_profile(&old_name)?.into_api(&active));
        }
        let mut profile = self.read_profile(&old_name)?;
        self.ensure_profile_available(&new_name, Some(&old_name))?;

        let mut settings = self.read_settings()?;
        let mut changes = Changes::default();
        profile.name = new_name.clone();
        profile.updated_at = now_stamp();
        changes.json(self.profile_path(&old_name), &profile)?;
        if settings.active_profile == old_name {
            settings.active_profile = new_name.clone();
            changes.json(self.settings_path(), &settings)?;
        }
        changes.rename = Some((old_name, new_name));
        self.commit_changes(changes)?;
        Ok(profile.into_api(&settings.active_profile))
    }

    pub fn delete_profile(&self, name: &str) -> Result<Settings, GuiError> {
        let name = normalize_profile_name(name)?;
        self.read_profile(&name)?;
        let profiles = self.list_profiles()?;
        if profiles.len() <= 1 {
            return Err(GuiError::InvalidProfile(
                "cannot delete the last profile".to_string(),
            ));
        }

        let mut settings = self.read_settings()?;
        let replacement = profiles
            .iter()
            .find(|profile| profile.name != name)
            .map(|profile| profile.name.clone())
            .ok_or_else(|| {
                GuiError::InvalidProfile("cannot delete the last profile".to_string())
            })?;
        let mut changes = Changes::default();
        for entry in fs::read_dir(self.profile_dir(&name))? {
            let entry = entry?;
            if !entry.file_type()?.is_file()
                || !PROFILE_FILES.contains(&entry.file_name().to_string_lossy().as_ref())
            {
                return Err(GuiError::InvalidProfile(format!(
                    "profile directory contains unsupported path: {}",
                    entry.path().display()
                )));
            }
            changes.files.push((entry.path(), None));
        }
        if settings.active_profile == name {
            settings.active_profile = replacement;
            changes.json(self.settings_path(), &settings)?;
        }
        changes.delete = Some(name);
        self.commit_changes(changes)?;
        self.settings()
    }

    pub fn import_public_document(
        &self,
        profile_name: &str,
        document_text: &str,
        source_kind: &str,
        source_path: Option<&str>,
    ) -> Result<ImportReport, GuiError> {
        self.import_document(
            profile_name,
            RecordInput::PublicJson(document_text),
            source_kind,
            source_path,
        )
    }

    pub fn import_document(
        &self,
        profile_name: &str,
        input: RecordInput<'_>,
        source_kind: &str,
        source_path: Option<&str>,
    ) -> Result<ImportReport, GuiError> {
        let mut loaded = self.load_profile(profile_name)?;
        let profile_name = &loaded.profile.name;
        let map = bundled_map(&loaded.locale)?;
        canonicalize_items(self.records_for_merge(&mut loaded.records), map);
        self.read_last_run(profile_name)?;
        let ImportedProfile {
            records: merged,
            user,
            mut report,
        } = merge_document(
            profile_name,
            loaded.data(),
            map,
            input,
            (source_kind, source_path),
        )?;
        let mut changes = Changes::default();
        if merged != *loaded.records {
            changes.records(self.records_path(profile_name), merged)?;
        }
        if user != loaded.user {
            changes.user(self.user_path(profile_name), &user)?;
        }
        self.commit_changes(changes)?;
        if let Err(error) = self.write_last_run(profile_name, &report) {
            report.warnings.push(format!("last-run.json: {error}"));
        }
        Ok(report)
    }

    pub fn import_document_with_backup(
        &self,
        profile_name: &str,
        input: RecordInput<'_>,
        source_kind: &str,
        source_path: Option<&str>,
    ) -> Result<ImportReport, GuiError> {
        let backup = self.create_generated_data_backup()?;
        let mut report = self.import_document(profile_name, input, source_kind, source_path)?;
        self.finish_backup(&backup, &mut report.warnings);
        Ok(report)
    }

    pub fn profile_record_ids(&self, profile_name: &str) -> Result<Vec<String>, GuiError> {
        let profile_name = normalize_profile_name(profile_name)?;
        self.read_profile(&profile_name)?;
        Ok(self
            .read_records(&profile_name, &self.read_settings()?.locale)?
            .iter()
            .map(|record| record.record_id.clone())
            .collect())
    }

    pub fn profile_record_keys(&self, profile_name: &str) -> Result<Vec<String>, GuiError> {
        let profile_name = normalize_profile_name(profile_name)?;
        self.read_profile(&profile_name)?;
        Ok(self
            .read_records(&profile_name, &self.read_settings()?.locale)?
            .iter()
            .map(record_semantic_key)
            .collect())
    }

    pub fn default_run_raw_path(&self) -> PathBuf {
        self.root
            .join("data/runs")
            .join(format!("raw-{}.jsonl", now_unique_stamp()))
    }
}
