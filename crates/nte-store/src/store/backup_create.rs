impl JsonStore {
    fn generated_backup_path(&self) -> PathBuf {
        self.root
            .join("data/backups")
            .join(format!("backup-{}.zip", now_unique_stamp()))
    }

    fn create_generated_data_backup(&self) -> Result<DataBackup, GuiError> {
        self.create_data_backup_at(self.generated_backup_path())
    }

    pub fn create_data_backup(&self) -> Result<DataBackup, GuiError> {
        let backup = self.create_generated_data_backup()?;
        if let Err(e) = self.cleanup_generated_backups_keep_latest(&backup) {
            eprintln!("backup saved. Cleanup failed: {e}");
        }
        Ok(backup)
    }

    pub fn create_data_backup_at(&self, path: impl AsRef<Path>) -> Result<DataBackup, GuiError> {
        let path = path.as_ref().to_path_buf();
        self.write_backup(&path)?;
        Ok(DataBackup { path })
    }

    fn write_backup(&self, path: &Path) -> Result<BackupReport, GuiError> {
        let created_at = now_stamp();
        nte_core::prepare_export_path(path)?;
        let file = AtomicWriteFile::options().read(true).open(path)?;
        let mut zip = ZipWriter::new(file.as_file().try_clone()?);
        let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut files = Vec::new();
        self.add_backup_file(&mut zip, options, Path::new("settings.json"), &mut files)?;
        for profile in self.list_profiles()? {
            let dir = Path::new("profiles").join(validate_profile_name(&profile.name)?);
            for name in PROFILE_FILES {
                let relative = dir.join(name);
                if matches!(name, "last-run.json" | "user.json")
                    && !self.root.join("data").join(&relative).try_exists()?
                {
                    continue;
                }
                self.add_backup_file(&mut zip, options, &relative, &mut files)?;
            }
        }
        let manifest = serde_json::json!({
            "schema": "nte-gacha-exporter-data-backup",
            "schema_version": 1,
            "created_at": created_at,
            "files": files,
        });
        zip.start_file("manifest.json", options)?;
        zip.write_all(&serde_json::to_vec_pretty(&manifest)?)?;
        zip.write_all(b"\n")?;
        let completed = zip.finish()?;
        drop(zip);
        let snapshot = Self::parse_backup_snapshot(completed)?;
        file.commit()?;
        let profiles = snapshot.profiles;
        Ok(BackupReport {
            warnings: Vec::new(),
            path: path.to_string_lossy().to_string(),
            profile_count: profiles.len() as u64,
            record_count: profiles.values().map(|p| p.records.len() as u64).sum(),
            manual_count: profiles
                .values()
                .filter_map(|p| p.user.as_ref())
                .map(|u| u.manual.len() as u64)
                .sum(),
            created_at,
        })
    }

    pub fn create_data_backup_report(
        &self,
        path: Option<impl AsRef<Path>>,
    ) -> Result<BackupReport, GuiError> {
        if let Some(path) = path {
            return self.write_backup(path.as_ref());
        }
        let path = self.generated_backup_path();
        let mut report = self.write_backup(&path)?;
        self.finish_backup(&DataBackup { path }, &mut report.warnings);
        Ok(report)
    }

    pub fn restore_data_backup(&self, backup: &DataBackup) -> Result<(), GuiError> {
        self.restore_data_backup_report(&backup.path).map(|_| ())
    }

    pub fn restore_data_backup_report(
        &self,
        path: impl AsRef<Path>,
    ) -> Result<RestoreReport, GuiError> {
        let source_path = path.as_ref().to_string_lossy().to_string();
        let snapshot = self.read_backup_snapshot(path.as_ref())?;
        let backup = self.create_generated_data_backup()?;
        let mut report = self.apply_backup_snapshot(snapshot, &source_path)?;
        self.finish_backup(&backup, &mut report.warnings);
        Ok(report)
    }

    fn finish_backup(&self, backup: &DataBackup, warnings: &mut Vec<String>) {
        if let Err(e) = self.cleanup_generated_backups_keep_latest(backup) {
            warnings.push(format!("backup cleanup: {e}"));
        }
    }
}
