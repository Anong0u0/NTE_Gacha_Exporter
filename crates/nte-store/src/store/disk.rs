impl RecordSnapshot {
    fn new(source: String, locale: &str, mut records: Vec<InternalRecord>) -> Self {
        normalize_records(&mut records);
        sort_records(&mut records);
        Self {
            source,
            locale: locale.to_owned(),
            records: Arc::new(records),
            analysis: None,
        }
    }
}

impl JsonStore {
    fn find_profile(&self, name: &str) -> Result<Option<String>, GuiError> {
        if !self.profile_dir(name).try_exists()? {
            return Ok(None);
        }
        let profile: DiskProfile = read_json(&self.profile_path(name))?;
        Ok(Some(profile.name))
    }

    /// Runs before the marker is written, as a failure on an unusable name may not roll back.
    fn check_profile_names<'a>(
        &self,
        names: impl IntoIterator<Item = &'a str>,
    ) -> Result<(), GuiError> {
        let dir = self
            .root
            .join(format!("data/.names-{}", now_unique_stamp()));
        fs::create_dir(&dir)?;
        let result = names.into_iter().try_for_each(|name| {
            // Windows also reports success for `NUL`, which creates nothing,
            // and for `a.`, which creates `a`.
            if fs::create_dir(dir.join(name)).is_ok() && has_entry(&dir, name)? {
                Ok(())
            } else {
                Err(GuiError::InvalidProfileName(name.to_owned()))
            }
        });
        let _ = fs::remove_dir_all(&dir);
        result
    }

    /// `renaming` may already own the directory when only its case changes.
    fn ensure_profile_available(
        &self,
        name: &str,
        renaming: Option<&str>,
    ) -> Result<(), GuiError> {
        self.check_profile_names([name])?;
        match self.find_profile(name)? {
            Some(existing) if Some(existing.as_str()) != renaming => {
                Err(GuiError::ProfileAlreadyExists(existing))
            }
            _ => Ok(()),
        }
    }

    fn read_settings(&self) -> Result<DiskSettings, GuiError> {
        self.require_ready()?;
        read_json(&self.settings_path())
    }

    fn write_settings(&self, settings: &DiskSettings) -> Result<(), GuiError> {
        write_json(&self.settings_path(), settings)
    }

    fn read_profile(&self, name: &str) -> Result<DiskProfile, GuiError> {
        let path = self.profile_path(name);
        let profile: DiskProfile = read_json(&path)?;
        if profile.name != name {
            return Err(file_error(
                &path,
                "profile name does not match the directory",
            ));
        }
        Ok(profile)
    }

    fn read_records(
        &self,
        profile_name: &str,
        locale: &str,
    ) -> Result<Arc<Vec<InternalRecord>>, GuiError> {
        let path = self.records_path(profile_name);
        let Some(source) = read_optional(&path)? else {
            return Ok(Arc::default());
        };
        // External edits can preserve both length and modification time.
        let mut last = self.last_records.lock().expect("record cache poisoned");
        if let Some(cached) = last.as_ref()
            && cached.locale == locale
            && cached.source == source
        {
            return Ok(Arc::clone(&cached.records));
        }
        let disk = migrate_disk_records(parse_json(&path, &source)?, bundled_map(locale)?)
            .map_err(|e| file_error(&path, e))?;
        let snapshot = RecordSnapshot::new(source, locale, disk.records);
        let records = Arc::clone(&snapshot.records);
        *last = Some(snapshot);
        Ok(records)
    }

    fn records_for_merge<'a>(
        &self,
        records: &'a mut Arc<Vec<InternalRecord>>,
    ) -> &'a mut Vec<InternalRecord> {
        // Release the cache's reference first. Only concurrent readers require a copy.
        self.last_records
            .lock()
            .expect("record cache poisoned")
            .take_if(|cached| Arc::ptr_eq(&cached.records, records));
        Arc::make_mut(records)
    }

    fn read_last_run(&self, profile_name: &str) -> Result<Option<ImportReport>, GuiError> {
        let path = self.last_run_path(profile_name);
        if !path.try_exists()? {
            return Ok(None);
        }
        let disk: DiskLastRun = read_json(&path)?;
        Ok(Some(disk.report))
    }

    fn write_last_run(&self, profile_name: &str, report: &ImportReport) -> Result<(), GuiError> {
        write_json(
            &self.last_run_path(profile_name),
            &DiskLastRun {
                schema_version: 1,
                report,
            },
        )
    }

    fn settings_path(&self) -> PathBuf {
        self.root.join("data/settings.json")
    }

    fn profiles_dir(&self) -> PathBuf {
        self.root.join("data/profiles")
    }

    fn profile_dir(&self, name: &str) -> PathBuf {
        self.profiles_dir().join(name)
    }

    fn profile_path(&self, name: &str) -> PathBuf {
        self.profile_dir(name).join("profile.json")
    }

    fn records_path(&self, name: &str) -> PathBuf {
        self.profile_dir(name).join("records.json")
    }

    fn last_run_path(&self, name: &str) -> PathBuf {
        self.profile_dir(name).join("last-run.json")
    }

    fn add_backup_file(
        &self,
        zip: &mut ZipWriter<fs::File>,
        options: FileOptions,
        relative: &Path,
        files: &mut Vec<String>,
    ) -> Result<(), GuiError> {
        let path = self.root.join("data").join(relative);
        let name = relative.to_string_lossy().replace('\\', "/");
        zip.start_file(&name, options)?;
        std::io::copy(&mut fs::File::open(path)?, zip)?;
        files.push(name);
        Ok(())
    }
}
