impl JsonStore {
    pub fn profile_analysis_view(
        &self,
        profile_name: &str,
        locale: &str,
        selection: &DashboardSelection,
        record_filter: &RecordFilter,
    ) -> Result<ProfileAnalysisView, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        let last_run = self.read_last_run(&loaded.profile.name)?;
        profile_analysis_view(
            loaded.profile.clone(),
            last_run,
            loaded.data(),
            bundled_map(locale)?,
            selection,
            record_filter,
        )
    }

    pub fn dashboard_overview(
        &self,
        profile_name: &str,
        locale: &str,
    ) -> Result<DashboardOverview, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        let last_run = self.read_last_run(&loaded.profile.name)?;
        dashboard_overview(
            loaded.profile.clone(),
            last_run,
            loaded.data(),
            bundled_map(locale)?,
        )
    }

    pub fn pool_kind_detail(
        &self,
        profile_name: &str,
        locale: &str,
        pool_kind: PoolKind,
    ) -> Result<PoolKindDetail, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        pool_kind_detail(loaded.data(), bundled_map(locale)?, pool_kind)
    }

    pub fn dashboard_selection_detail(
        &self,
        profile_name: &str,
        locale: &str,
        selection: &DashboardSelection,
    ) -> Result<DashboardSelectionDetail, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        dashboard_selection_detail(loaded.data(), bundled_map(locale)?, selection)
    }

    pub fn dashboard_scope_detail(
        &self,
        profile_name: &str,
        locale: &str,
        selection: &DashboardSelection,
    ) -> Result<DashboardSelectionDetail, GuiError> {
        self.dashboard_selection_detail(profile_name, locale, selection)
    }

    pub fn list_records(
        &self,
        profile_name: &str,
        locale: &str,
        filter: &RecordFilter,
    ) -> Result<RecordList, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        list_records(loaded.data(), bundled_map(locale)?, filter)
    }

    pub fn record_page(
        &self,
        profile_name: &str,
        locale: &str,
        filter: &RecordFilter,
    ) -> Result<RecordList, GuiError> {
        self.list_records(profile_name, locale, filter)
    }

    pub fn record_position(
        &self,
        profile_name: &str,
        locale: &str,
        filter: &RecordFilter,
        record_id: &str,
    ) -> Result<Option<usize>, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        record_position(loaded.data(), bundled_map(locale)?, filter, record_id)
    }

    pub fn record_filter_options(
        &self,
        profile_name: &str,
        locale: &str,
    ) -> Result<RecordFilterOptions, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        record_filter_options(loaded.data(), bundled_map(locale)?)
    }

    pub fn export_public_json(
        &self,
        profile_name: &str,
        locale: &str,
        path: impl AsRef<Path>,
    ) -> Result<(), GuiError> {
        let loaded = self.load_profile(profile_name)?;
        export_public_json(path.as_ref(), loaded.data(), bundled_map(locale)?, locale)
    }

    pub fn export_csv(
        &self,
        profile_name: &str,
        locale: &str,
        path: impl AsRef<Path>,
    ) -> Result<(), GuiError> {
        let loaded = self.load_profile(profile_name)?;
        export_csv(path.as_ref(), loaded.data(), bundled_map(locale)?)
    }

    fn bootstrap(&self, defaults: &StoreDefaults) -> Result<(), GuiError> {
        fs::create_dir_all(self.root.join("data"))?;
        fs::create_dir_all(self.profiles_dir())?;
        fs::create_dir_all(self.root.join("data/backups"))?;
        fs::create_dir_all(self.root.join("data/runs"))?;
        if !self.settings_path().exists() {
            validate_locale(&defaults.locale)?;
            validate_ui_locale(&defaults.ui_locale)?;
            self.write_settings(&DiskSettings {
                schema_version: 1,
                active_profile: DEFAULT_PROFILE.to_string(),
                locale: defaults.locale.clone(),
                ui_locale: defaults.ui_locale.clone(),
                update_channel: DEFAULT_UPDATE_CHANNEL.to_string(),
                check_updates_on_startup: DEFAULT_CHECK_UPDATES_ON_STARTUP,
                skipped_update_version: None,
                capture_auto_page_enabled: true,
                capture_full_update_enabled: false,
                capture_windivert_backend_enabled: false,
            })?;
        } else {
            let mut settings = self.read_settings()?;
            if settings.locale.trim().is_empty() {
                settings.locale = defaults.locale.clone();
            }
            settings.ui_locale =
                normalize_ui_locale_or_default(&settings.ui_locale, &defaults.ui_locale)?;
            validate_locale(&settings.locale)?;
            self.write_settings(&settings)?;
        }
        let profiles = self.list_profiles()?;
        if !profiles.iter().any(|profile| profile.active) {
            let active_profile = match profiles.first() {
                Some(profile) => profile.name.clone(),
                None => self.create_profile(DEFAULT_PROFILE)?.name,
            };
            self.set_active_profile(&active_profile)?;
        }
        self.migrate_record_files()?;
        Ok(())
    }
}
