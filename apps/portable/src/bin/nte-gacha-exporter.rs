#![cfg_attr(all(windows, not(test)), no_main, windows_subsystem = "windows")]

#[cfg(all(windows, not(test)))]
#[path = "launcher/windows.rs"]
mod windows;

#[cfg(not(windows))]
fn main() -> std::io::Result<()> {
    use std::env;
    use std::process::{Command, Stdio};

    let launcher = env::current_exe()?;
    let root = launcher.parent().expect("launcher has a parent directory");
    Command::new(root.join("app/nte-gacha-exporter-desktop"))
        .args(env::args_os().skip(1))
        .current_dir(root)
        .env("NTE_GACHA_EXPORTER_ROOT", root)
        .env("NTE_GACHA_EXPORTER_PORTABLE_ROOT", root)
        .env("NTE_GACHA_EXPORTER_LAUNCHER", &launcher)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}
