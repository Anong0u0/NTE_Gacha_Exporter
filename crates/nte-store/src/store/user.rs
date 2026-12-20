struct LoadedProfile {
    profile: Profile,
    locale: String,
    records: Arc<Vec<InternalRecord>>,
    user: UserData,
    today: String,
}

impl LoadedProfile {
    fn data(&self) -> ProfileData<'_> {
        ProfileData {
            records: &self.records,
            user: &self.user,
            today: &self.today,
        }
    }
}

fn local_today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

impl JsonStore {
    fn load_profile(&self, profile_name: &str) -> Result<LoadedProfile, GuiError> {
        let name = validate_profile_name(profile_name)?;
        let settings = self.read_settings()?;
        let profile = self.read_profile(&name)?.into_api(&settings.active_profile);
        Ok(LoadedProfile {
            records: self.read_records(&profile.name, &settings.locale)?,
            locale: settings.locale,
            user: self.read_user(&profile.name)?,
            today: local_today(),
            profile,
        })
    }

    fn user_path(&self, name: &str) -> PathBuf {
        self.profile_dir(name).join("user.json")
    }

    fn read_user(&self, profile_name: &str) -> Result<UserData, GuiError> {
        let path = self.user_path(profile_name);
        if !path.exists() {
            return Ok(UserData::default());
        }
        disk_user_data(&fs::read_to_string(&path)?)
    }

    fn write_user(&self, profile_name: &str, user: &UserData) -> Result<(), GuiError> {
        write_json(
            &self.user_path(profile_name),
            &DiskUser {
                schema_version: USER_SCHEMA_VERSION,
                data: user,
            },
        )
    }

    pub fn user_catalog(&self, profile_name: &str, locale: &str) -> Result<UserCatalog, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        user_catalog(loaded.data(), bundled_map(locale)?)
    }

    pub fn user_preview(
        &self,
        profile_name: &str,
        locale: &str,
        change: &UserChange,
        last_id: Option<&str>,
    ) -> Result<UserPreview, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        user_preview(loaded.data(), bundled_map(locale)?, change, last_id)
    }

    pub fn table_import_preview(
        &self,
        profile_name: &str,
        locale: &str,
        request: &TableImportRequest,
    ) -> Result<TableImportPreview, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        let map = bundled_map(locale)?;
        let importer = {
            let mut last = self
                .table_importer
                .lock()
                .expect("table importer cache poisoned");
            match last.as_ref() {
                Some(importer) if std::ptr::eq(map, importer.map()) => importer.clone(),
                _ => last.insert(TableImporter::new(map)?).clone(),
            }
        };
        importer.preview(loaded.data(), request)
    }

    pub fn user_apply(
        &self,
        profile_name: &str,
        locale: &str,
        change: &UserChange,
    ) -> Result<UserApplyResult, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        let applied = apply_user_change(loaded.data(), bundled_map(locale)?, change)?;
        self.write_user(&loaded.profile.name, &applied.user)?;
        self.touch_profile(&loaded.profile.name)?;
        Ok(UserApplyResult {
            undo: applied.undo,
            focus: applied.focus,
        })
    }
}

fn carry_pulls(
    before: (&[InternalRecord], &UserData),
    replaced: &[ManualRecord],
    after: (&[InternalRecord], &UserData),
    map: &MapData,
) -> Result<UserData, GuiError> {
    let today = local_today();
    let [before, after] = [before, after].map(|(records, user)| ProfileData {
        records,
        user,
        today: &today,
    });
    carry_user_pulls(before, replaced, after, map)
}

fn disk_user_data(text: &str) -> Result<UserData, GuiError> {
    #[derive(Deserialize)]
    struct Header {
        schema_version: u32,
    }

    // Read the version independently to avoid buffering a flattened record list.
    let header: Header = serde_json::from_str(text)?;
    if header.schema_version != USER_SCHEMA_VERSION {
        return Err(GuiError::InvalidDocument(format!(
            "unsupported user schema_version: {}",
            header.schema_version
        )));
    }
    Ok(serde_json::from_str(text)?)
}
