use sha2::{Digest, Sha256};

#[derive(Default)]
struct Changes {
    files: Vec<(PathBuf, Option<String>)>,
    rename: Option<(String, String)>,
    delete: Option<String>,
}

impl Changes {
    fn json(&mut self, path: PathBuf, value: &impl Serialize) -> Result<(), GuiError> {
        let mut text = serde_json::to_string_pretty(value)?;
        text.push('\n');
        self.files.push((path, Some(text)));
        Ok(())
    }

    fn records(&mut self, path: PathBuf, records: Vec<InternalRecord>) -> Result<(), GuiError> {
        self.json(
            path,
            &DiskRecords {
                schema_version: RECORDS_SCHEMA_VERSION,
                records,
            },
        )
    }

    fn user(&mut self, path: PathBuf, user: &UserData) -> Result<(), GuiError> {
        self.json(
            path,
            &DiskUser {
                schema_version: USER_SCHEMA_VERSION,
                data: user,
            },
        )
    }
}

// The marker contains only the files touched by this operation. Removing it commits
// the batch. Until then rollback is repeatable, even after interruption during recovery.
#[derive(Serialize, Deserialize)]
struct Pending {
    files: Vec<Original>,
    rename: Option<(String, String)>,
}

#[derive(Serialize, Deserialize)]
struct Original {
    path: String,
    content: Option<String>,
    replacement: Option<[u8; 32]>,
}

fn read_optional(path: &Path) -> Result<Option<String>, GuiError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(file_error(path, e)),
    }
}

/// Unlike a path lookup, tells apart names that differ only in case.
fn has_entry(dir: &Path, name: &str) -> std::io::Result<bool> {
    for entry in fs::read_dir(dir)? {
        if entry?.file_name() == name {
            return Ok(true);
        }
    }
    Ok(false)
}

fn fingerprint(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

fn replace_file(path: &Path, content: Option<&str>) -> Result<(), GuiError> {
    if let Some(text) = content {
        let mut file = AtomicWriteFile::open(path)?;
        file.write_all(text.as_bytes())?;
        file.commit()?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

impl JsonStore {
    fn pending_path(&self) -> PathBuf {
        self.root.join("data/.pending.json")
    }

    fn require_ready(&self) -> Result<(), GuiError> {
        let path = self.pending_path();
        if path.try_exists()? {
            return Err(file_error(
                &path,
                "recovery pending. Close other programs using the data and restart the app",
            ));
        }
        Ok(())
    }

    fn commit_changes(&self, changes: Changes) -> Result<(), GuiError> {
        self.require_ready()?;
        if changes.rename.is_none() && changes.delete.is_none() && changes.files.len() <= 1 {
            if let Some((path, value)) = changes.files.first() {
                replace_file(path, value.as_deref()).map_err(|e| file_error(path, e))?;
            }
            return Ok(());
        }
        let data = self.root.join("data");
        let mut files = Vec::new();
        let mut writes = Vec::new();
        for (path, value) in changes.files {
            let content = read_optional(&path)?;
            if content == value {
                continue;
            }
            let relative = path.strip_prefix(&data).map_err(|e| file_error(&path, e))?;
            files.push(Original {
                path: relative.to_string_lossy().replace('\\', "/"),
                content,
                replacement: value.as_deref().map(fingerprint),
            });
            writes.push((path, value));
        }
        let pending = Pending {
            files,
            rename: changes.rename,
        };
        let marker = self.pending_path();
        write_json(&marker, &pending).map_err(|e| file_error(&marker, e))?;
        let apply = || -> Result<(), GuiError> {
            #[cfg(test)]
            interrupt_write("prepared");
            for (path, value) in writes {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }
                replace_file(&path, value.as_deref()).map_err(|e| file_error(&path, e))?;
                #[cfg(test)]
                interrupt_write(path.file_name().unwrap().to_str().unwrap());
            }
            if let Some((old, new)) = &pending.rename {
                fs::rename(self.profile_dir(old), self.profile_dir(new))?;
            }
            if let Some(name) = changes.delete {
                fs::remove_dir(self.profile_dir(&name))?;
            }
            #[cfg(test)]
            interrupt_write("applied");
            fs::remove_file(&marker)?;
            Ok(())
        };
        if let Err(error) = apply() {
            self.rollback(&pending)
                .map_err(|cause| self.recovery_error(cause))?;
            return Err(error);
        }
        Ok(())
    }

    fn recovery_error(&self, cause: GuiError) -> GuiError {
        file_error(
            &self.pending_path(),
            format!("recovery pending. Resolve the file error and restart the app. {cause}"),
        )
    }

    fn recover_pending(&self) -> Result<(), GuiError> {
        let path = self.pending_path();
        if path.try_exists()? {
            let pending: Pending = read_json(&path)?;
            self.rollback(&pending)
                .map_err(|e| self.recovery_error(e))?;
        }
        Ok(())
    }

    fn rollback(&self, pending: &Pending) -> Result<(), GuiError> {
        let data = self.root.join("data");
        for original in &pending.files {
            let name = &original.path;
            if name == "settings.json" {
                continue;
            }
            let profile = profile_dir_from_path(name).ok_or_else(|| {
                GuiError::InvalidDocument(format!("invalid recovery path: {name}"))
            })?;
            normalize_profile_name(profile)?;
        }
        if let Some((old, new)) = &pending.rename {
            let (old, new) = (normalize_profile_name(old)?, normalize_profile_name(new)?);
            let dir = self.profiles_dir();
            if has_entry(&dir, &new)? && !has_entry(&dir, &old)? {
                fs::rename(self.profile_dir(&new), self.profile_dir(&old))?;
            }
        }
        for original in pending.files.iter().rev() {
            let path = data.join(&original.path);
            let current = read_optional(&path)?;
            if current == original.content {
                continue;
            }
            if current.as_deref().map(fingerprint) != original.replacement {
                return Err(file_error(
                    &path,
                    "file changed outside the app; original retained in recovery file",
                ));
            }
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            replace_file(&path, original.content.as_deref()).map_err(|e| file_error(&path, e))?;
            #[cfg(test)]
            interrupt_write("recovering");
        }
        for original in &pending.files {
            if original.content.is_none() && original.path.ends_with("/profile.json") {
                let dir = data.join(&original.path);
                if let Some(parent) = dir.parent()
                    && parent.try_exists()?
                {
                    // An interrupted atomic write can leave a temporary file. Keep
                    // all leftovers outside the set of profiles read at startup.
                    if let Err(error) = fs::remove_dir(parent) {
                        if error.kind() != std::io::ErrorKind::DirectoryNotEmpty {
                            return Err(file_error(parent, error));
                        }
                        let leftover = data.join(format!(".interrupted-{}", now_unique_stamp()));
                        fs::rename(parent, leftover).map_err(|e| file_error(parent, e))?;
                    }
                }
            }
        }
        fs::remove_file(self.pending_path())?;
        Ok(())
    }
}

#[cfg(test)]
fn interrupt_write(step: &str) {
    if std::env::var("NTE_TEST_INTERRUPT").as_deref() == Ok(step) {
        std::process::exit(87);
    }
}
