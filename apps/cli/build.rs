use std::env;
use std::fs;
use std::path::{Path, PathBuf};

// Render the full command tree once, including clap's generated help commands.
type Deferred<T> = T;
include!("../../crates/nte-assets/src/pack_build/defaults.rs");
include!("src/cli/options.rs");

fn collect_help(cmd: &mut clap::Command, name: &str, pages: &mut Vec<String>) {
    cmd.set_bin_name(name);
    pages.push(cmd.render_help().ansi().to_string());
    for child in cmd.get_subcommands_mut() {
        let child_name = format!("{name} {}", child.get_name());
        collect_help(child, &child_name, pages);
    }
}

fn main() {
    let mut pages = Vec::new();
    collect_help(&mut Cli::command(), "{exe}", &mut pages);
    let output = Path::new(&env::var_os("OUT_DIR").unwrap()).join("help.txt");
    fs::write(output, pages.join("\0")).unwrap();
    println!("cargo:rerun-if-changed=src/cli/options.rs");
    println!("cargo:rerun-if-changed=../../crates/nte-assets/src/pack_build/defaults.rs");
}
