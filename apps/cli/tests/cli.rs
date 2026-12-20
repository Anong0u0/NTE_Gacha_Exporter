use std::path::PathBuf;
use std::process::Command;

use serde_json::{Value, json};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_nte-gacha-exporter-cli"))
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sample.raw.jsonl")
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn version_prints_package_version() {
    let output = Command::new(bin()).arg("--version").output().unwrap();

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        env!("CARGO_PKG_VERSION")
    );
}

#[test]
fn product_version_is_managed_by_workspace_cargo_toml() {
    let root = workspace_root();
    let desktop = std::fs::read_to_string(root.join("apps/desktop/src-tauri/Cargo.toml")).unwrap();
    let package_json: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("apps/desktop/package.json")).unwrap(),
    )
    .unwrap();
    let cargo_toml = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();

    assert!(cargo_toml.contains("[workspace.package]"));
    assert!(cargo_toml.contains(&format!("version = \"{}\"", env!("CARGO_PKG_VERSION"))));
    assert!(desktop.contains("version.workspace = true"));
    assert!(package_json.get("version").is_none());
}

#[test]
fn replay_writes_public_outputs() {
    let tmp = tempfile::tempdir().unwrap();
    let json = tmp.path().join("history.json");
    let csv = tmp.path().join("history.csv");

    let output = Command::new(bin())
        .args([
            "replay",
            fixture().to_str().unwrap(),
            "--json",
            json.to_str().unwrap(),
            "--csv",
            csv.to_str().unwrap(),
        ])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let public = std::fs::read_to_string(json).unwrap();
    let data: Value = serde_json::from_str(&public).unwrap();
    let count = data["nte"]["list"].as_array().unwrap().len();
    assert_eq!(count, 2);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).lines().next(),
        Some(format!("records={count}").as_str())
    );
    assert!(public.contains("\"schema\": \"nte-gacha-export\""));
    assert!(public.contains("\"nte\""));
    assert!(!public.contains("\"_debug\""));
    assert!(std::fs::read_to_string(csv).unwrap().contains("獲得時間"));
}

#[test]
fn replay_reports_bad_raw() {
    let tmp = tempfile::tempdir().unwrap();
    let raw = tmp.path().join("bad.raw.jsonl");
    std::fs::write(&raw, "{}\n").unwrap();

    let output = Command::new(bin())
        .args(["replay", raw.to_str().unwrap()])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("capture_start"));
}

#[test]
fn help_does_not_expose_removed_tui_or_debug_json() {
    let output = Command::new(bin()).arg("--help").output().unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("tui"));
    assert!(!stdout.contains("debug-json"));
}

#[test]
fn nested_help_uses_the_invoked_filename_and_the_selected_command() {
    let temp = tempfile::tempdir().unwrap();
    let filename = format!("my cli{}", std::env::consts::EXE_SUFFIX);
    let exe = temp.path().join(&filename);
    std::fs::copy(bin(), &exe).unwrap();
    let help = |args: &[&str]| {
        let output = Command::new(&exe)
            .env("NO_COLOR", "1")
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    };
    let pack = help(&["assets", "pack", "build", "--help"]);
    assert_eq!(pack, help(&["help", "assets", "pack", "build"]));
    assert!(pack.contains(&format!("Usage: {filename} assets pack build")));
    assert!(pack.contains("--quality"));
    assert!(help(&["maps", "build", "-h"]).contains("--out-dir"));
    assert!(help(&["maps", "help", "help"]).contains(&format!("Usage: {filename} maps help")));

    let missing = Command::new(exe)
        .env("NO_COLOR", "1")
        .arg("maps")
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(2));
    assert!(missing.stdout.is_empty());
    assert!(String::from_utf8_lossy(&missing.stderr).contains(&format!("Usage: {filename} maps ")));
}

#[test]
fn capture_help_exposes_windivert_flags() {
    let output = Command::new(bin())
        .args(["capture", "--help"])
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("--windivert"));
    assert!(stdout.contains("--install-windivert"));
    assert!(!stdout.contains("--no-filter"));
}

#[test]
fn maps_build_writes_core_and_locale_overlay_without_touching_catalog() {
    let tmp = tempfile::tempdir().unwrap();
    let assets = tmp.path().join("NTE_Assets");
    let out_dir = tmp.path().join("maps");
    write_minimal_assets(&assets);
    std::fs::create_dir_all(&out_dir).unwrap();
    let catalog_path = out_dir.join("banner-occurrences.json");
    std::fs::write(&catalog_path, "maintained catalog").unwrap();

    let full_build = Command::new(bin())
        .args([
            "maps",
            "build",
            "--assets-root",
            assets.to_str().unwrap(),
            "--out-dir",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();

    assert!(
        full_build.status.success(),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&full_build.stdout),
        String::from_utf8_lossy(&full_build.stderr)
    );
    let locale_build = Command::new(bin())
        .args([
            "maps",
            "build",
            "--assets-root",
            assets.to_str().unwrap(),
            "--locale",
            "zh-Hant",
            "--out-dir",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        locale_build.status.success(),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&locale_build.stdout),
        String::from_utf8_lossy(&locale_build.stderr)
    );
    let stdout = String::from_utf8_lossy(&locale_build.stdout);
    assert!(stdout.contains("zh-Hant: items=1 pools=2 labels=4"));

    let core: Value =
        serde_json::from_str(&std::fs::read_to_string(out_dir.join("core.json")).unwrap()).unwrap();
    let overlay: Value = serde_json::from_str(
        &std::fs::read_to_string(out_dir.join("locales/zh-Hant.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(core["schema"], "nte-map-core");
    assert_eq!(core["schema_version"], 1);
    assert!(core["items"]["1010"].get("name").is_none());
    assert_eq!(overlay["schema"], "nte-map-locale");
    assert_eq!(overlay["schema_version"], 1);
    assert_eq!(overlay["items"]["1010"]["name"], "Character·Nanali");
    assert_eq!(
        core["banner_sources"]["Lottery_Permanent"]["banner_type"],
        "standard"
    );
    assert_eq!(
        std::fs::read_to_string(catalog_path).unwrap(),
        "maintained catalog"
    );
}

fn write_minimal_assets(root: &std::path::Path) {
    write_json(
        root.join("Localization/zh-Hant/game.json"),
        json!({
            "ST_Common": {
                "item_type_3": "Character"
            },
            "ST_Item": {
                "char_1010": "Nanali"
            },
            "ST_Ui": {
                "BPUI_LotteryDiceRecord_biaozhunqipan": "標準棋盤",
                "BPUI_LotteryDiceRecord_xiandingqipan": "限定棋盤",
                "UW_LotteryBase_BP_Hupanyanmu": "弧盤研募",
                "Lottery_Kachimingcheng_changzhu": "世間奇遇",
                "Lottery_Kachimingcheng_nanali": "王牌一代目"
            }
        }),
    );
    write_json(
        root.join("DataTable/Character/DT_Character.json"),
        json!({"Rows": {
            "1010": {
                "ItemName": {"Key": "char_1010", "TableId": "ST_Item"},
                "ItemQuality": "EItemQuality::ITEM_QUALITY_ORANGE"
            }
        }}),
    );
    write_json(
        root.join("DataTable/Gacha/GachaIllustrate.json"),
        json!({"Rows": {"1010": {}}}),
    );
}

fn write_json(path: PathBuf, value: Value) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
}
