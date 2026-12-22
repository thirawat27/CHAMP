//! Unpacking downloaded archives (runtimes and add-ons) so that no entry can
//! land outside its destination folder.

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;

const BUFFER_BYTES: usize = 1024 * 1024;

fn open(archive_path: &Path) -> Result<BufReader<File>, String> {
    let file = File::open(archive_path).map_err(|e| format!("Failed to open archive: {}", e))?;
    Ok(BufReader::with_capacity(BUFFER_BYTES, file))
}

/// Extract a ZIP archive into `dest`.
///
/// `enclosed_name` rejects absolute paths and `..`, so an unsafe entry fails
/// the extraction instead of writing outside `dest`. On Unix a file becomes
/// executable when the archive says so or when `force_executable` (given the
/// entry's path inside the archive) does, since ZIPs made on Windows carry no
/// execute bits. Symlinks (PostgreSQL for macOS has many) follow the same rules
/// as in a tar: inside `dest` only, and nothing is placed through one.
pub(crate) fn extract_zip(
    archive_path: &Path,
    dest: &Path,
    force_executable: impl Fn(&Path) -> bool,
) -> Result<(), String> {
    let mut archive = zip::ZipArchive::new(open(archive_path)?)
        .map_err(|e| format!("Failed to read ZIP: {}", e))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| format!("Failed to read ZIP entry: {}", e))?;
        let Some(relative) = entry.enclosed_name() else {
            return Err(format!(
                "Unsafe path in archive: {}",
                entry.name().unwrap_or_default()
            ));
        };
        let out = dest.join(&relative);
        if entry.is_dir() {
            if passes_through_symlink(dest, &relative.join("_")) {
                return Err(format!(
                    "Unsafe path in archive: {} goes through a link",
                    relative.display()
                ));
            }
            fs::create_dir_all(&out).map_err(|e| format!("Failed to create folder: {}", e))?;
            continue;
        }
        if passes_through_symlink(dest, &relative) {
            return Err(format!(
                "Unsafe path in archive: {} goes through a link",
                relative.display()
            ));
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create folder: {}", e))?;
        }
        // Replaced, not written through, when an earlier install left a link.
        if fs::symlink_metadata(&out).is_ok_and(|meta| meta.file_type().is_symlink()) {
            fs::remove_file(&out).map_err(|e| format!("Failed to replace link: {}", e))?;
        }
        if entry.unix_mode().is_some_and(is_symlink_mode) {
            let mut target = String::new();
            entry
                .read_to_string(&mut target)
                .map_err(|e| format!("Failed to read ZIP link: {}", e))?;
            if !link_stays_inside(&relative, Path::new(&target), tar::EntryType::Symlink) {
                return Err(format!(
                    "Unsafe link in archive: {} -> {}",
                    relative.display(),
                    target
                ));
            }
            create_symlink(&target, &out)?;
            continue;
        }
        let file = File::create(&out).map_err(|e| format!("Failed to create file: {}", e))?;
        let mut target = BufWriter::with_capacity(BUFFER_BYTES, file);
        // Flushed explicitly: dropping a BufWriter hides a failed final write
        // (a full disk) and leaves a truncated file behind.
        io::copy(&mut entry, &mut target)
            .and_then(|_| target.flush())
            .map_err(|e| format!("Failed to unpack file: {}", e))?;

        let archived_executable = entry.unix_mode().is_some_and(|mode| mode & 0o111 != 0);
        if archived_executable || force_executable(&relative) {
            make_executable(&out)?;
        }
    }
    Ok(())
}

/// Whether a Unix mode (`st_mode`) describes a symlink.
fn is_symlink_mode(mode: u32) -> bool {
    const FILE_TYPE: u32 = 0o170_000;
    const SYMLINK: u32 = 0o120_000;
    mode & FILE_TYPE == SYMLINK
}

#[cfg(unix)]
fn create_symlink(target: &str, link: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(target, link).map_err(|e| format!("Failed to create link: {}", e))
}

/// Creating a symlink needs a privilege on Windows, and no archive CHAMP
/// installs there has one, so the target path is kept as a text file.
#[cfg(not(unix))]
fn create_symlink(target: &str, link: &Path) -> Result<(), String> {
    fs::write(link, target).map_err(|e| format!("Failed to unpack file: {}", e))
}

/// Extract a `.tar.gz` archive into `dest`.
pub(crate) fn extract_tar_gz(archive_path: &Path, dest: &Path) -> Result<(), String> {
    unpack_tar(
        flate2::read::GzDecoder::new(open(archive_path)?),
        archive_path,
        dest,
    )
}

/// Extract a `.tar.xz` archive into `dest`.
pub(crate) fn extract_tar_xz(archive_path: &Path, dest: &Path) -> Result<(), String> {
    unpack_tar(
        xz2::read::XzDecoder::new(open(archive_path)?),
        archive_path,
        dest,
    )
}

fn unpack_tar(reader: impl Read, archive_path: &Path, dest: &Path) -> Result<(), String> {
    let fail = |e: io::Error| format!("Failed to extract {}: {}", archive_path.display(), e);
    fs::create_dir_all(dest).map_err(fail)?;
    let mut archive = tar::Archive::new(reader);
    for entry in archive.entries().map_err(fail)? {
        let mut entry = entry.map_err(fail)?;
        // `unpack_in` refuses entry paths that escape `dest`, but a symlink's
        // *target* may still point anywhere (`marker.txt -> ~/.bashrc`), and
        // CHAMP later writes into and chmods files in this folder.
        if matches!(
            entry.header().entry_type(),
            tar::EntryType::Symlink | tar::EntryType::Link
        ) {
            let path = entry.path().map_err(fail)?.into_owned();
            let target = entry.link_name().map_err(fail)?.unwrap_or_default();
            if !link_stays_inside(&path, &target, entry.header().entry_type()) {
                return Err(format!(
                    "Unsafe link in archive {}: {} -> {}",
                    archive_path.display(),
                    path.display(),
                    target.display()
                ));
            }
        }
        // Each link is checked as written, but links compose: `x -> .` then
        // `x/y -> ..` puts `y` (and `..`) somewhere the text never says.
        // So no entry may be placed through a link created earlier.
        let path = entry.path().map_err(fail)?.into_owned();
        if passes_through_symlink(dest, &path) {
            return Err(format!(
                "Unsafe path in archive {}: {} goes through a link",
                archive_path.display(),
                path.display()
            ));
        }
        entry.unpack_in(dest).map_err(fail)?;
    }
    Ok(())
}

/// Whether any folder on the way to `path` (inside `dest`) is a symlink on
/// disk. The entry itself may be a link; only its parents count.
fn passes_through_symlink(dest: &Path, path: &Path) -> bool {
    let mut current = dest.to_path_buf();
    let parents: Vec<_> = path
        .parent()
        .map(|p| p.components().collect())
        .unwrap_or_default();
    for component in parents {
        if let std::path::Component::Normal(part) = component {
            current.push(part);
            if fs::symlink_metadata(&current).is_ok_and(|meta| meta.file_type().is_symlink()) {
                return true;
            }
        }
    }
    false
}

/// Whether a link entry at `path` (relative to the archive root) pointing at
/// `target` resolves inside the archive root. Symlink targets are relative to
/// the link's folder; hard-link targets to the archive root.
pub(crate) fn link_stays_inside(path: &Path, target: &Path, kind: tar::EntryType) -> bool {
    use std::path::Component;
    if target.is_absolute() || target.as_os_str().is_empty() {
        return false;
    }
    let mut depth: usize = 0;
    let base = if kind == tar::EntryType::Symlink {
        path.parent().unwrap_or(Path::new(""))
    } else {
        Path::new("")
    };
    for component in base.components().chain(target.components()) {
        match component {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir => match depth.checked_sub(1) {
                Some(up) => depth = up,
                None => return false,
            },
            Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    true
}

/// Add execute permission (`a+rx`, owner write) on Unix; nothing elsewhere.
pub(crate) fn make_executable(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(path)
            .map_err(|e| format!("Failed to read permissions: {}", e))?
            .permissions();
        permissions.set_mode(permissions.mode() | 0o755);
        fs::set_permissions(path, permissions)
            .map_err(|e| format!("Failed to mark {} executable: {}", path.display(), e))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_zip(path: &Path, entries: &[(&str, &[u8], u32)]) {
        let mut writer = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, data, mode) in entries {
            let options = zip::write::SimpleFileOptions::default().unix_permissions(*mode);
            writer.start_file(*name, options).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn link_targets_must_stay_inside_the_archive() {
        use tar::EntryType::{Link, Symlink};
        let ok = |path: &str, target: &str, kind| {
            link_stays_inside(Path::new(path), Path::new(target), kind)
        };
        assert!(ok("bin/php", "php8.5", Symlink));
        assert!(ok("lib/a/libx.so", "../libx.so.1", Symlink));
        assert!(ok("bin/tool", "bin/real", Link));
        assert!(!ok("caddy_installed.txt", "/home/user/.bashrc", Symlink));
        assert!(!ok("bin/x", "../../etc/passwd", Symlink));
        assert!(!ok("x", "../outside", Link));
        assert!(!ok("x", "", Symlink));
    }

    fn write_zip_with_link(path: &Path, link: &str, target: &str) {
        let mut writer = zip::ZipWriter::new(File::create(path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("lib/libpq.5.dylib", options).unwrap();
        writer.write_all(b"library").unwrap();
        writer.add_symlink(link, target, options).unwrap();
        writer.finish().unwrap();
    }

    #[test]
    fn a_zip_symlink_must_stay_inside_and_becomes_a_link() {
        let temp = tempfile::tempdir().unwrap();
        let zip = temp.path().join("pg.zip");
        write_zip_with_link(&zip, "lib/libpq.dylib", "../../outside");
        let error = extract_zip(&zip, &temp.path().join("bad"), |_| false).unwrap_err();
        assert!(error.contains("Unsafe link"), "{error}");

        write_zip_with_link(&zip, "lib/libpq.dylib", "libpq.5.dylib");
        let dest = temp.path().join("good");
        extract_zip(&zip, &dest, |_| false).unwrap();
        // Again over the first install, as an update does.
        extract_zip(&zip, &dest, |_| false).unwrap();
        let link = dest.join("lib/libpq.dylib");
        assert_eq!(
            fs::read_to_string(dest.join("lib/libpq.5.dylib")).unwrap(),
            "library"
        );
        #[cfg(unix)]
        assert_eq!(fs::read_link(&link).unwrap(), Path::new("libpq.5.dylib"));
        #[cfg(not(unix))]
        assert_eq!(fs::read_to_string(&link).unwrap(), "libpq.5.dylib");
    }

    #[test]
    fn a_tar_with_an_escaping_symlink_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let archive_path = dir.path().join("evil.tar.gz");
        {
            let encoder = flate2::write::GzEncoder::new(
                File::create(&archive_path).unwrap(),
                flate2::Compression::fast(),
            );
            let mut builder = tar::Builder::new(encoder);
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(tar::EntryType::Symlink);
            header.set_size(0);
            builder
                .append_link(&mut header, "marker.txt", "../../outside.txt")
                .unwrap();
            builder.into_inner().unwrap().finish().unwrap();
        }
        let error = extract_tar_gz(&archive_path, &dir.path().join("dest")).unwrap_err();
        assert!(error.contains("Unsafe link"), "{error}");
    }

    #[test]
    fn zip_entries_unpack_inside_dest() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("pkg.zip");
        write_zip(&archive, &[("app/index.php", b"<?php", 0o644)]);
        let dest = dir.path().join("dest");

        extract_zip(&archive, &dest, |_| false).unwrap();
        assert_eq!(
            fs::read_to_string(dest.join("app/index.php")).unwrap(),
            "<?php"
        );
    }

    #[cfg(unix)]
    #[test]
    fn zip_execute_bits_come_from_the_archive_or_the_caller() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("pkg.zip");
        write_zip(
            &archive,
            &[
                ("tool", b"#!", 0o755),
                ("forced", b"#!", 0o644),
                ("page.php", b"<?php", 0o644),
            ],
        );
        let dest = dir.path().join("dest");
        extract_zip(&archive, &dest, |path| path == Path::new("forced")).unwrap();

        let executable =
            |name: &str| fs::metadata(dest.join(name)).unwrap().permissions().mode() & 0o111 != 0;
        assert!(executable("tool"));
        assert!(executable("forced"));
        assert!(!executable("page.php"));
    }
}
