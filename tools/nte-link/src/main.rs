use std::ffi::OsString;
use std::fs;
use std::io::{BufWriter, Write};
use std::process::{Command, ExitCode};

use anyhow::{Context, Result, ensure};
use object::{Object, ObjectSection, ObjectSymbol, SymbolKind};
use tempfile::NamedTempFile;

mod layout;

fn write_layout(data: &[u8], output: impl Write) -> Result<()> {
    // In the release build, fat LTO emits one COFF object with a section per function.
    let file = object::File::parse(data)?;
    let mut code = Vec::new();
    let mut constants = Vec::new();
    for symbol in file.symbols() {
        let Some(section) = symbol.section_index() else {
            continue;
        };
        let name = symbol.name()?;
        match symbol.kind() {
            SymbolKind::Text if name.starts_with("_R") => {
                code.push((name, file.section_by_index(section)?.data()?));
            }
            SymbolKind::Data if name.starts_with("anon.") => {
                let section = file.section_by_index(section)?;
                constants.push((section.align(), section.data()?, name));
            }
            _ => {}
        }
    }
    ensure!(!code.is_empty(), "no Rust functions in release LTO object");
    code.sort_unstable_by(|a, b| a.1.cmp(b.1).then_with(|| a.0.cmp(b.0)));
    let mut writer = BufWriter::new(output);
    for id in layout::arrange(&code) {
        writeln!(writer, "{}", code[id].0)?;
    }
    // Group LLVM constants by alignment to reduce padding, then by shared byte prefixes.
    constants.sort_unstable();
    for (_, _, name) in constants {
        writeln!(writer, "{name}")?;
    }
    writer.flush()?;
    Ok(())
}

fn main() -> Result<ExitCode> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let object = args
        .iter()
        .find(|arg| arg.as_encoded_bytes().ends_with(b".rcgu.o"))
        .context("expected Rust LTO object in linker arguments")?;
    let mut order = NamedTempFile::new()?;
    write_layout(&fs::read(object)?, &mut order)?;
    let path = order.into_temp_path();
    let mut hint = OsString::from("--Xlink=/order:@");
    hint.push(&path);
    let status = Command::new("rust-lld").args(args).arg(hint).status()?;
    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
