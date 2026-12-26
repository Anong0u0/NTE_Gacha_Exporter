use super::*;
use std::path::Path;
use std::process::Command;

fn document() -> String {
    public_document(vec![record(
        "game",
        "CardPool_Character",
        "1010",
        "2026-05-02 10:00:20",
    )])
}

fn interrupt(root: &Path, operation: &str, stage: &str) {
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "store_tests::recovery::interrupted_changes_recover_before_bootstrap",
        ])
        .env("NTE_TEST_ROOT", root)
        .env("NTE_TEST_OPERATION", operation)
        .env("NTE_TEST_INTERRUPT", stage)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(87),
        "{operation} {stage}: {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn run_child(root: &Path) {
    let store = JsonStore::open(root).unwrap();
    match std::env::var("NTE_TEST_OPERATION").unwrap().as_str() {
        "import" => {
            store
                .import_public_document("default", &document(), "json", None)
                .unwrap();
        }
        "full" => {
            store
                .import_document_with_backup(
                    "default",
                    nte_core::RecordInput::PublicJson(&document()),
                    "full",
                    None,
                )
                .unwrap();
        }
        "create" => {
            store.create_profile("new").unwrap();
        }
        "delete" => {
            store.delete_profile("default").unwrap();
        }
        "rename" => {
            store.rename_profile("default", "new").unwrap();
        }
        "rename case" => {
            store.rename_profile("default", "Default").unwrap();
        }
        "restore" => {
            store
                .restore_data_backup_report(root.join("restore.zip"))
                .unwrap();
        }
        _ => panic!("test should have interrupted recovery"),
    }
}

fn prepare(root: &Path) {
    let store = JsonStore::open(root).unwrap();
    store.create_profile("other").unwrap();
    let user = json!({"schema_version":1,"manual":[{
        "id":"m1","pool_kind":"monopoly_limited","item_id":"1010",
        "time":"2026-05-01 10:00:20","pulls":40
    }],"current_pity":{"monopoly_limited":{"five":30,"four":null}}});
    std::fs::write(
        root.join("data/profiles/default/user.json"),
        user.to_string(),
    )
    .unwrap();
}

#[test]
fn interrupted_changes_recover_before_bootstrap() {
    if let Some(root) = std::env::var_os("NTE_TEST_ROOT") {
        run_child(Path::new(&root));
        return;
    }
    for (op, stage) in [
        ("import", "prepared"),
        ("import", "records.json"),
        ("import", "user.json"),
        ("full", "records.json"),
        ("full", "user.json"),
        ("create", "profile.json"),
        ("rename", "profile.json"),
        ("rename", "settings.json"),
        ("rename", "applied"),
        ("rename case", "settings.json"),
        ("rename case", "applied"),
        ("delete", "settings.json"),
        ("delete", "applied"),
        ("restore", "profile.json"),
        ("restore", "last-run.json"),
        ("restore", "settings.json"),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        prepare(root);
        if op == "restore" {
            let source = JsonStore::open(root.join("source")).unwrap();
            source.create_profile("new").unwrap();
            source.set_active_profile("new").unwrap();
            source
                .import_public_document("default", &document(), "json", None)
                .unwrap();
            source
                .create_data_backup_at(root.join("restore.zip"))
                .unwrap();
        }
        let original = || {
            [
                "settings.json",
                "profiles/default/profile.json",
                "profiles/default/user.json",
                "profiles/default/records.json",
                "profiles/other/records.json",
            ]
            .map(|name| std::fs::read(root.join("data").join(name)).unwrap())
        };
        let before = original();
        interrupt(root, op, stage);
        if stage == "user.json" {
            interrupt(root, "recover", "recovering");
        }
        let store = JsonStore::open(root).unwrap();
        assert_eq!(original(), before, "{op} {stage}");
        assert_eq!(store.settings().unwrap().active_profile, "default");
        assert!(!root.join("data/profiles/new").exists());
        assert!(!root.join("data/profiles/default/last-run.json").exists());
        assert!(!root.join("data/.pending.json").exists());
        assert_eq!(store.list_profiles().unwrap().len(), 2);
    }
}

#[test]
fn recovery_preserves_external_changes_and_can_resume() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    prepare(root);
    let records = root.join("data/profiles/default/records.json");
    let original = std::fs::read(&records).unwrap();
    interrupt(root, "import", "records.json");
    let written = std::fs::read(&records).unwrap();
    std::fs::write(&records, b"external edit").unwrap();
    let err = JsonStore::open(root).err().unwrap().to_string();
    assert!(err.contains("recovery pending") && err.contains("records.json"));
    assert_eq!(std::fs::read(&records).unwrap(), b"external edit");
    assert!(root.join("data/.pending.json").exists());
    std::fs::write(&records, written).unwrap();
    JsonStore::open(root).unwrap();
    assert_eq!(std::fs::read(records).unwrap(), original);
}

#[test]
fn interrupted_creation_with_a_leftover_temporary_file_can_reopen() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    prepare(root);
    interrupt(root, "create", "profile.json");
    let dir = root.join("data/profiles/new");
    std::fs::write(dir.join(".records.json.ABC123"), b"partial").unwrap();
    let store = JsonStore::open(root).unwrap();
    assert_eq!(store.list_profiles().unwrap().len(), 2);
    assert!(!dir.exists());
    store.create_profile("new").unwrap();
}

#[cfg(windows)]
#[test]
fn locked_recovery_keeps_originals_until_restart_after_unlock() {
    use std::os::windows::fs::OpenOptionsExt;
    for (op, stage, file) in [
        ("import", "records.json", "profiles/default/records.json"),
        ("import", "user.json", "profiles/default/user.json"),
        ("rename", "profile.json", "profiles/default/profile.json"),
        ("rename", "settings.json", "settings.json"),
        ("import", "user.json", ".pending.json"),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        prepare(root);
        let data = root.join("data");
        let read = || {
            [
                "settings.json",
                "profiles/default/profile.json",
                "profiles/default/records.json",
                "profiles/default/user.json",
            ]
            .map(|name| std::fs::read(data.join(name)).unwrap())
        };
        let original = read();
        interrupt(root, op, stage);
        let lock = std::fs::File::options()
            .read(true)
            .share_mode(1)
            .open(data.join(file))
            .unwrap();
        let error = JsonStore::open(root).err().unwrap().to_string();
        assert!(error.contains("recovery pending"), "{error}");
        assert!(data.join(".pending.json").is_file());
        drop(lock);
        JsonStore::open(root).unwrap();
        assert_eq!(read(), original);
        assert!(!data.join(".pending.json").exists());
    }
}
