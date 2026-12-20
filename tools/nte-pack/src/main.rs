use std::env;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use rawzip::{CompressionMethod, ZipArchiveWriter, time::UtcDateTime};
use walkdir::WalkDir;

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let root = PathBuf::from(args.next().context("expected portable directory")?);
    let output = args.next().context("expected output ZIP")?;
    write_archive(&root, BufWriter::new(File::create(output)?))?.flush()?;
    Ok(())
}

fn write_archive<W: Write>(root: &Path, output: W) -> Result<W> {
    let mut zip = ZipArchiveWriter::new(output);
    let timestamp =
        UtcDateTime::from_unix(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64);
    for name in ["nte-gacha-exporter.exe", "nte-gacha-exporter-cli.exe"] {
        add_file(&mut zip, root, name, timestamp)?;
    }
    // A reused stage may contain user records and previous update downloads.
    for name in ["data/", "update/", "update/downloads/", "update/staging/"] {
        zip.new_dir(name).last_modified(timestamp).create()?;
    }
    for entry in WalkDir::new(root.join("app")).sort_by_file_name() {
        let entry = entry?;
        let relative = entry.path().strip_prefix(root)?;
        let name = relative.to_string_lossy().replace('\\', "/");
        if entry.file_type().is_dir() {
            zip.new_dir(&format!("{name}/"))
                .last_modified(timestamp)
                .create()?;
        } else {
            add_file(&mut zip, root, &name, timestamp)?;
        }
    }
    Ok(zip.finish()?)
}

fn add_file<W: Write>(
    zip: &mut ZipArchiveWriter<W>,
    root: &Path,
    name: &str,
    timestamp: UtcDateTime,
) -> Result<()> {
    let path = root.join(name);
    let file = zip.new_file(name).last_modified(timestamp);
    if name.ends_with(".webp") {
        let (mut entry, config) = file.start()?;
        let mut writer = config.wrap(&mut entry);
        io::copy(&mut File::open(path)?, &mut writer)?;
        let (_, descriptor) = writer.finish()?;
        entry.finish(descriptor)?;
    } else {
        let bytes = fs::read(path)?;
        let (mut entry, config) = file
            .compression_method(CompressionMethod::Deflate)
            .start()?;
        // libdeflate compresses a whole buffer. rawzip computes the CRC on the original bytes.
        let mut checksum = config.wrap(io::sink());
        checksum.write_all(&bytes)?;
        let (_, descriptor) = checksum.finish()?;
        entry.write_all(&nte_pack::deflate(&bytes))?;
        entry.finish(descriptor)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read};
    use zip::{CompressionMethod, ZipArchive};

    #[test]
    fn archive_contains_only_release_files_and_empty_writable_directories() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let icon = "app/assets-pack/current/assets/icon.webp";
        for name in [
            "nte-gacha-exporter.exe",
            "nte-gacha-exporter-cli.exe",
            "app/主程式.exe",
            icon,
            "data/profiles/default/records.json",
            "update/downloads/old.zip",
            "update/staging/release.json",
        ] {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, name).unwrap();
        }
        let bytes = write_archive(root, Vec::new()).unwrap();
        let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
        for dir in ["data/", "update/", "update/downloads/", "update/staging/"] {
            assert!(zip.by_name(dir).unwrap().is_dir());
        }
        let mut files = 0;
        for i in 0..zip.len() {
            let mut file = zip.by_index(i).unwrap();
            let date = file.last_modified();
            assert!((1..=12).contains(&date.month()) && (1..=31).contains(&date.day()));
            if file.is_dir() {
                continue;
            }
            files += 1;
            let expected = if file.name() == icon {
                CompressionMethod::Stored
            } else {
                CompressionMethod::Deflated
            };
            assert_eq!(file.compression(), expected);
            let mut content = String::new();
            file.read_to_string(&mut content).unwrap();
            assert_eq!(content, file.name());
            assert!(!content.starts_with("data/") && !content.starts_with("update/"));
        }
        assert_eq!(files, 4);
    }
}
