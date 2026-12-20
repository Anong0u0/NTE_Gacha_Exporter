impl JsonStore {
    fn analysis(
        &self,
        profile_name: &str,
        locale: &str,
    ) -> Result<(Profile, Arc<AnalysisSnapshot<'static>>), GuiError> {
        let loaded = self.load_profile(profile_name)?;
        let mut last = self.last_records.lock().expect("record cache poisoned");
        // Another reader can switch profiles between loading the data and taking the lock.
        let current = last
            .as_mut()
            .filter(|entry| Arc::ptr_eq(&entry.records, &loaded.records));
        if let Some(cached) = current.as_ref().and_then(|entry| entry.analysis.as_ref())
            && cached.today == loaded.today
            && cached.locale == locale
            && cached.user == loaded.user
        {
            return Ok((loaded.profile, Arc::clone(&cached.snapshot)));
        }
        let snapshot = Arc::new(AnalysisSnapshot::new(loaded.data(), bundled_map(locale)?)?);
        if let Some(entry) = current {
            entry.analysis = Some(CachedAnalysis {
                today: loaded.today,
                locale: locale.to_owned(),
                user: loaded.user,
                snapshot: Arc::clone(&snapshot),
            });
        }
        Ok((loaded.profile, snapshot))
    }

    fn snapshot(
        &self,
        profile_name: &str,
        locale: &str,
    ) -> Result<Arc<AnalysisSnapshot<'static>>, GuiError> {
        Ok(self.analysis(profile_name, locale)?.1)
    }

    pub fn profile_analysis_view(
        &self,
        profile_name: &str,
        locale: &str,
        selection: &DashboardSelection,
        record_filter: &RecordFilter,
    ) -> Result<ProfileAnalysisView, GuiError> {
        let (profile, snapshot) = self.analysis(profile_name, locale)?;
        let last_run = self.read_last_run(&profile.name)?;
        Ok(snapshot.profile_analysis_view(profile, last_run, selection, record_filter))
    }

    pub fn dashboard_overview(
        &self,
        profile_name: &str,
        locale: &str,
    ) -> Result<DashboardOverview, GuiError> {
        let (profile, snapshot) = self.analysis(profile_name, locale)?;
        let last_run = self.read_last_run(&profile.name)?;
        Ok(snapshot.dashboard_overview(profile, last_run))
    }

    pub fn pool_kind_detail(
        &self,
        profile_name: &str,
        locale: &str,
        pool_kind: PoolKind,
    ) -> Result<PoolKindDetail, GuiError> {
        Ok(self
            .snapshot(profile_name, locale)?
            .pool_kind_detail(pool_kind)
            .into())
    }

    pub fn dashboard_selection_detail(
        &self,
        profile_name: &str,
        locale: &str,
        selection: &DashboardSelection,
    ) -> Result<DashboardSelectionDetail, GuiError> {
        Ok(self
            .snapshot(profile_name, locale)?
            .dashboard_selection_detail(selection))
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
        Ok(self.snapshot(profile_name, locale)?.list_records(filter))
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
        Ok(self
            .snapshot(profile_name, locale)?
            .record_position(filter, record_id))
    }

    pub fn record_filter_options(
        &self,
        profile_name: &str,
        locale: &str,
    ) -> Result<RecordFilterOptions, GuiError> {
        Ok(self.snapshot(profile_name, locale)?.record_filter_options())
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
        self.snapshot(profile_name, locale)?
            .export_csv(path.as_ref())
    }

    fn bootstrap(&self, defaults: &StoreDefaults) -> Result<(), GuiError> {
        fs::create_dir_all(self.root.join("data"))?;
        fs::create_dir_all(self.profiles_dir())?;
        fs::create_dir_all(self.root.join("data/backups"))?;
        fs::create_dir_all(self.root.join("data/runs"))?;
        if !self.settings_path().try_exists()? {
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
            let path = self.settings_path();
            let previous = fs::read_to_string(&path).map_err(|e| file_error(&path, e))?;
            let mut settings: DiskSettings = parse_json(&path, &previous)?;
            if settings.locale.trim().is_empty() {
                settings.locale = defaults.locale.clone();
            }
            settings.ui_locale =
                normalize_ui_locale_or_default(&settings.ui_locale, &defaults.ui_locale)?;
            validate_locale(&settings.locale)?;
            let mut normalized = serde_json::to_string_pretty(&settings)?;
            normalized.push('\n');
            if previous != normalized {
                self.write_settings(&settings)?;
            }
        }
        let profiles = self.list_profiles()?;
        if !profiles.iter().any(|profile| profile.active) {
            let active_profile = match profiles.first() {
                Some(profile) => profile.name.clone(),
                None => self.create_profile(DEFAULT_PROFILE)?.name,
            };
            self.set_active_profile(&active_profile)?;
        }
        self.migrate_record_files(&profiles)?;
        Ok(())
    }
}
