use std::collections::BTreeMap;
#[cfg(windows)]
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use nte_assets::{
    AssetPackBuildOptions, DEFAULT_WEBP_QUALITY, asset_pack_source_from_git, build_asset_maps,
    build_assets_pack, find_assets_root,
};
use nte_automation::{AutoPageOptions, AutoPageOutcome, AutoPageStatus, run_auto_page};
use nte_capture::{
    CaptureBackend, CaptureOptions, CaptureProgress, CaptureRecordBuilder, CaptureStrategy,
    CaptureStrategyKind, ParsedRow, build_capture_import, candidate_ports, capture_doctor,
    capture_live, detect_pppoe, find_process_pid, is_admin, read_raw_capture,
};
use nte_core::{available_locales, bundled_map, export_capture};

const EXE_NAME: &str = "HTGame.exe";

pub fn run() -> ! {
    let code = match dispatch() {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{}", error.message);
            error.code
        }
    };
    std::process::exit(code);
}

fn dispatch() -> CliResult<()> {
    let cli = parse_cli();
    if cli.version {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    match cli.command {
        Some(Command::Replay(args)) => replay(args.0),
        Some(Command::Capture(args)) => capture(args.0),
        Some(Command::Doctor) => doctor(),
        Some(Command::Maps { command }) => match command {
            MapsCommand::List => {
                for locale in available_locales() {
                    println!("{locale}");
                }
                Ok(())
            }
            MapsCommand::Build(args) => maps_build(args.0),
        },
        Some(Command::Assets { command }) => match command {
            AssetsCommand::Pack { command } => match command {
                AssetsPackCommand::Build(args) => assets_pack_build(args.0),
            },
        },
        None => {
            let mut command = with_help(Cli::command(), false);
            command.print_help().map_err(CliError::from_error)?;
            println!();
            Err(CliError::new(2, "command is required"))
        }
    }
}
