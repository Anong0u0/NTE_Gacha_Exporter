struct LoadedProfile {
    profile: Profile,
    records: Vec<InternalRecord>,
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
        let profile = self.profile_for_api(profile_name)?;
        Ok(LoadedProfile {
            records: self.read_records(&profile.name)?,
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
        disk_user_data(read_json(&path)?)
    }

    fn write_user(&self, profile_name: &str, user: &UserData) -> Result<(), GuiError> {
        write_json(
            &self.user_path(profile_name),
            &DiskUser {
                schema_version: USER_SCHEMA_VERSION,
                data: user.clone(),
            },
        )
    }

    pub fn user_catalog(&self, profile_name: &str, locale: &str) -> Result<UserCatalog, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        user_catalog(loaded.data(), &load_map(locale)?)
    }

    pub fn user_preview(
        &self,
        profile_name: &str,
        locale: &str,
        change: &UserChange,
        last_id: Option<&str>,
    ) -> Result<UserPreview, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        user_preview(loaded.data(), &load_map(locale)?, change, last_id)
    }

    pub fn table_import_preview(
        &self,
        profile_name: &str,
        locale: &str,
        request: &TableImportRequest,
    ) -> Result<TableImportPreview, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        let context = table_import_context(loaded.data(), &load_map(locale)?)?;
        preview_table_import(request, &context)
    }

    pub fn user_apply(
        &self,
        profile_name: &str,
        locale: &str,
        change: &UserChange,
    ) -> Result<UserApplyResult, GuiError> {
        let loaded = self.load_profile(profile_name)?;
        let applied = apply_user_change(loaded.data(), &load_map(locale)?, change)?;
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

fn disk_user_data(disk: DiskUser) -> Result<UserData, GuiError> {
    if disk.schema_version != USER_SCHEMA_VERSION {
        return Err(GuiError::InvalidDocument(format!(
            "unsupported user schema_version: {}",
            disk.schema_version
        )));
    }
    Ok(disk.data)
}
