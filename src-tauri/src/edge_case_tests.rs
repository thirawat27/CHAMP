//! Adversarial edge-case tests for archive extraction, verified downloads,
//! file replacement, runtime detection, version parsing, ngrok, and Xdebug.
//! Several started as reproductions of real defects (symlink chains, logfmt
//! field boundaries) and now guard their fixes.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// helpers

fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
    let mut writer = zip::ZipWriter::new(File::create(path).unwrap());
    for (name, data) in entries {
        if name.ends_with('/') {
            writer
                .add_directory(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
        } else {
            writer
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(data).unwrap();
        }
    }
    writer.finish().unwrap();
}

enum TarItem<'a> {
    File(&'a str, &'a [u8]),
    Dir(&'a str),
    Symlink(&'a str, &'a str),
    HardLink(&'a str, &'a str),
    /// A file whose header name is written raw (no `..` check by the builder).
    RawNameFile(&'a str, &'a [u8]),
}

fn write_tar_gz(path: &Path, items: &[TarItem<'_>]) {
    let encoder =
        flate2::write::GzEncoder::new(File::create(path).unwrap(), flate2::Compression::fast());
    let mut builder = tar::Builder::new(encoder);
    for item in items {
        let mut header = tar::Header::new_gnu();
        header.set_mode(0o644);
        match item {
            TarItem::File(name, data) => {
                header.set_entry_type(tar::EntryType::Regular);
                header.set_size(data.len() as u64);
                builder.append_data(&mut header, name, *data).unwrap();
            }
            TarItem::Dir(name) => {
                header.set_entry_type(tar::EntryType::Directory);
                header.set_mode(0o755);
                header.set_size(0);
                builder.append_data(&mut header, name, &[][..]).unwrap();
            }
            TarItem::Symlink(name, target) => {
                header.set_entry_type(tar::EntryType::Symlink);
                header.set_size(0);
                builder.append_link(&mut header, name, target).unwrap();
            }
            TarItem::HardLink(name, target) => {
                header.set_entry_type(tar::EntryType::Link);
                header.set_size(0);
                builder.append_link(&mut header, name, target).unwrap();
            }
            TarItem::RawNameFile(name, data) => {
                header.set_entry_type(tar::EntryType::Regular);
                header.set_size(data.len() as u64);
                let raw = &mut header.as_gnu_mut().unwrap().name;
                raw.fill(0);
                raw[..name.len()].copy_from_slice(name.as_bytes());
                header.set_cksum();
                builder.append(&header, *data).unwrap();
            }
        }
    }
    builder.into_inner().unwrap().finish().unwrap();
}

fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

// ---------------------------------------------------------------------------
// archive::link_stays_inside

mod link_checks {
    use crate::archive::link_stays_inside;
    use std::path::Path;
    use tar::EntryType::{Link, Symlink};

    fn ok(path: &str, target: &str, kind: tar::EntryType) -> bool {
        link_stays_inside(Path::new(path), Path::new(target), kind)
    }

    #[test]
    fn dot_targets_stay_inside() {
        assert!(ok("x", ".", Symlink));
        assert!(ok("a/b", ".", Symlink));
        assert!(ok("a/b", "..", Symlink));
        assert!(ok("x", ".", Link));
    }

    #[test]
    fn curdir_then_parent_still_escapes() {
        assert!(!ok("x", "./../x", Symlink));
        assert!(!ok("./x", "../x", Symlink));
        assert!(!ok("x", "a/../../x", Symlink));
        assert!(!ok("a/b", "../../x", Symlink));
        assert!(!ok("x", "./../x", Link));
    }

    #[test]
    fn leading_curdir_in_entry_path_is_ignored() {
        assert!(ok("./a/b", "../c", Symlink));
        assert!(ok("./a/./b", "c", Symlink));
    }

    #[test]
    fn hard_link_targets_are_relative_to_the_root_not_the_entry() {
        // From a/b/c a `../x` symlink is inside; the same text as a hard link
        // target starts at the archive root and escapes.
        assert!(ok("a/b/c", "../x", Symlink));
        assert!(!ok("a/b/c", "../x", Link));
        assert!(ok("a/b/c", "a/x", Link));
    }

    #[test]
    fn deep_dive_then_climb_out_is_refused() {
        assert!(ok("a", "b/c/d/../../..", Symlink));
        assert!(!ok("a", "b/c/d/../../../..", Symlink));
    }

    #[test]
    fn absolute_and_empty_targets_are_refused() {
        assert!(!ok("x", "/", Symlink));
        assert!(!ok("x", "", Link));
        #[cfg(windows)]
        {
            assert!(!ok("x", r"C:\Windows", Symlink));
            assert!(!ok("x", r"\\server\share", Symlink));
            // Drive-relative (`C:x`) is not absolute, but has a Prefix.
            assert!(!ok("x", "C:x", Symlink));
            assert!(!ok("x", r"\Windows", Symlink));
        }
    }

    #[test]
    fn unicode_names_are_plain_components() {
        assert!(ok("ไฟล์/ลิงก์", "เป้าหมาย", Symlink));
        assert!(!ok("ไฟล์", "../เป้าหมาย", Symlink));
    }
}

// ---------------------------------------------------------------------------
// archive::extract_zip / extract_tar_gz

mod zip_extraction {
    use super::*;
    use crate::archive::extract_zip;

    #[test]
    fn zero_byte_zip_is_an_error_not_a_panic() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("empty.zip");
        File::create(&archive).unwrap();
        assert!(extract_zip(&archive, &dir.path().join("dest"), |_| false).is_err());
    }

    #[test]
    fn missing_archive_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let error = extract_zip(&dir.path().join("nope.zip"), dir.path(), |_| false).unwrap_err();
        assert!(error.contains("Failed to open archive"), "{error}");
    }

    #[test]
    fn html_page_saved_as_zip_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("page.zip");
        fs::write(&archive, "<!doctype html><html></html>").unwrap();
        assert!(extract_zip(&archive, &dir.path().join("dest"), |_| false).is_err());
    }

    #[test]
    fn an_empty_zip_extracts_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("none.zip");
        write_zip(&archive, &[]);
        let dest = dir.path().join("dest");
        extract_zip(&archive, &dest, |_| false).unwrap();
        assert!(listing(&dest).is_empty());
    }

    #[test]
    fn traversal_names_are_refused_and_write_nothing_outside() {
        for evil in ["../evil.txt", "a/../../evil.txt", "a/b/../../../evil.txt"] {
            let dir = tempfile::tempdir().unwrap();
            let archive = dir.path().join("evil.zip");
            write_zip(&archive, &[("ok.txt", b"ok"), (evil, b"pwned")]);
            let dest = dir.path().join("dest");
            let error = extract_zip(&archive, &dest, |_| false).unwrap_err();
            assert!(error.contains("Unsafe path"), "{evil}: {error}");
            assert!(!dir.path().join("evil.txt").exists(), "{evil}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn backslash_traversal_names_are_refused_on_windows() {
        for evil in [r"..\evil.txt", r"a\..\..\evil.txt", "ok.txt:stream"] {
            let dir = tempfile::tempdir().unwrap();
            let archive = dir.path().join("evil.zip");
            write_zip(&archive, &[(evil, b"pwned")]);
            let dest = dir.path().join("dest");
            assert!(extract_zip(&archive, &dest, |_| false).is_err(), "{evil}");
            assert!(!dir.path().join("evil.txt").exists(), "{evil}");
        }
        // A drive-relative name drops its prefix and stays inside dest.
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("drive.zip");
        write_zip(&archive, &[("C:evil.txt", b"x")]);
        let dest = dir.path().join("dest");
        if extract_zip(&archive, &dest, |_| false).is_ok() {
            assert_eq!(listing(&dest), vec!["evil.txt".to_string()]);
        }
        assert!(!dir.path().join("evil.txt").exists());
    }

    #[test]
    fn absolute_names_land_inside_dest() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("abs.zip");
        write_zip(&archive, &[("/abs/file.txt", b"x")]);
        let dest = dir.path().join("dest");
        // Either refused or re-rooted under dest; never written at `/abs`.
        if extract_zip(&archive, &dest, |_| false).is_ok() {
            assert_eq!(fs::read(dest.join("abs/file.txt")).unwrap(), b"x");
        }
        assert!(!Path::new("/abs/file.txt").exists());
    }

    #[test]
    fn inner_parent_components_that_stay_inside_are_normalized() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("norm.zip");
        write_zip(&archive, &[("a/../b.txt", b"b"), ("./c/./d.txt", b"d")]);
        let dest = dir.path().join("dest");
        extract_zip(&archive, &dest, |_| false).unwrap();
        assert_eq!(fs::read(dest.join("b.txt")).unwrap(), b"b");
        assert_eq!(fs::read(dest.join("c/d.txt")).unwrap(), b"d");
        assert!(!dest.join("a").exists());
    }

    #[test]
    fn directory_entry_then_file_with_the_same_name_fails_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("clash.zip");
        write_zip(&archive, &[("a/", b""), ("a", b"file")]);
        let dest = dir.path().join("dest");
        assert!(extract_zip(&archive, &dest, |_| false).is_err());
        assert!(dest.join("a").is_dir());
    }

    #[test]
    fn file_then_directory_under_it_fails_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("clash.zip");
        write_zip(&archive, &[("a", b"file"), ("a/b.txt", b"x")]);
        let dest = dir.path().join("dest");
        assert!(extract_zip(&archive, &dest, |_| false).is_err());
        assert_eq!(fs::read(dest.join("a")).unwrap(), b"file");
    }

    #[test]
    fn unicode_and_empty_entries_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("uni.zip");
        write_zip(
            &archive,
            &[
                ("ภาษาไทย/ไฟล์.php", "<?php // ทดสอบ".as_bytes()),
                ("empty.txt", b""),
            ],
        );
        let dest = dir.path().join("dest");
        extract_zip(&archive, &dest, |_| false).unwrap();
        assert_eq!(
            fs::read_to_string(dest.join("ภาษาไทย").join("ไฟล์.php")).unwrap(),
            "<?php // ทดสอบ"
        );
        assert_eq!(fs::metadata(dest.join("empty.txt")).unwrap().len(), 0);
    }

    #[test]
    fn existing_files_are_overwritten_not_appended() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("dest");
        fs::create_dir_all(&dest).unwrap();
        fs::write(dest.join("f.txt"), "a much longer previous content").unwrap();
        let archive = dir.path().join("over.zip");
        write_zip(&archive, &[("f.txt", b"new")]);
        extract_zip(&archive, &dest, |_| false).unwrap();
        assert_eq!(fs::read(dest.join("f.txt")).unwrap(), b"new");
    }

    #[test]
    fn force_executable_sees_the_relative_path() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("x.zip");
        write_zip(
            &archive,
            &[("./bin/tool", b"#!"), ("a/../page.php", b"<?php")],
        );
        let seen = std::sync::Mutex::new(Vec::new());
        extract_zip(&archive, &dir.path().join("dest"), |path| {
            seen.lock().unwrap().push(path.to_path_buf());
            false
        })
        .unwrap();
        let seen = seen.into_inner().unwrap();
        assert_eq!(
            seen,
            vec![PathBuf::from("bin").join("tool"), PathBuf::from("page.php")]
        );
    }
}

mod tar_extraction {
    use super::*;
    use crate::archive::{extract_tar_gz, extract_tar_xz};

    #[test]
    fn zero_byte_tar_gz_does_not_panic() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("empty.tar.gz");
        File::create(&archive).unwrap();
        // Whatever the result, nothing may be extracted.
        let dest = dir.path().join("dest");
        let _ = extract_tar_gz(&archive, &dest);
        assert!(listing(&dest).is_empty());
    }

    #[test]
    fn zero_byte_tar_xz_does_not_panic() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("empty.tar.xz");
        File::create(&archive).unwrap();
        let dest = dir.path().join("dest");
        let _ = extract_tar_xz(&archive, &dest);
        assert!(listing(&dest).is_empty());
    }

    #[test]
    fn garbage_tar_gz_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("junk.tar.gz");
        fs::write(&archive, b"<html>not gzip</html>").unwrap();
        let error = extract_tar_gz(&archive, &dir.path().join("dest")).unwrap_err();
        assert!(error.contains("Failed to extract"), "{error}");
    }

    #[test]
    fn missing_archive_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(extract_tar_gz(&dir.path().join("none.tar.gz"), dir.path()).is_err());
        assert!(extract_tar_xz(&dir.path().join("none.tar.xz"), dir.path()).is_err());
    }

    #[test]
    fn dot_slash_and_unicode_paths_unpack_inside() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("ok.tar.gz");
        write_tar_gz(
            &archive,
            &[
                TarItem::File("./a/b.txt", b"b"),
                TarItem::File("ไทย/ไฟล์.txt", "ข้อมูล".as_bytes()),
            ],
        );
        let dest = dir.path().join("dest");
        extract_tar_gz(&archive, &dest).unwrap();
        assert_eq!(fs::read(dest.join("a/b.txt")).unwrap(), b"b");
        assert_eq!(
            fs::read_to_string(dest.join("ไทย").join("ไฟล์.txt")).unwrap(),
            "ข้อมูล"
        );
    }

    #[test]
    fn parent_dir_entries_never_land_outside() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("evil.tar.gz");
        write_tar_gz(
            &archive,
            &[
                TarItem::RawNameFile("../evil.txt", b"pwned"),
                TarItem::RawNameFile("a/../../evil2.txt", b"pwned"),
            ],
        );
        let dest = dir.path().join("dest");
        let _ = extract_tar_gz(&archive, &dest);
        assert!(!dir.path().join("evil.txt").exists());
        assert!(!dir.path().join("evil2.txt").exists());
    }

    #[test]
    fn absolute_entry_paths_are_rerooted_inside_dest() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("abs.tar.gz");
        write_tar_gz(
            &archive,
            &[TarItem::RawNameFile("/abs-champ-test.txt", b"x")],
        );
        let dest = dir.path().join("dest");
        extract_tar_gz(&archive, &dest).unwrap();
        assert_eq!(fs::read(dest.join("abs-champ-test.txt")).unwrap(), b"x");
    }

    #[test]
    fn hard_link_to_a_later_entry_fails_instead_of_linking_outside() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("hl.tar.gz");
        write_tar_gz(
            &archive,
            &[
                TarItem::HardLink("early", "later.txt"),
                TarItem::File("later.txt", b"x"),
            ],
        );
        let dest = dir.path().join("dest");
        assert!(extract_tar_gz(&archive, &dest).is_err());
        assert!(!dest.join("early").exists());
    }

    #[test]
    fn hard_link_to_an_earlier_entry_shares_content() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("hl.tar.gz");
        write_tar_gz(
            &archive,
            &[
                TarItem::File("bin/php", b"elf"),
                TarItem::HardLink("bin/php8", "bin/php"),
            ],
        );
        let dest = dir.path().join("dest");
        extract_tar_gz(&archive, &dest).unwrap();
        assert_eq!(fs::read(dest.join("bin/php8")).unwrap(), b"elf");
    }

    #[test]
    fn escaping_hard_link_is_refused_before_unpacking() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("secret.txt"), "s").unwrap();
        let archive = dir.path().join("hl.tar.gz");
        write_tar_gz(&archive, &[TarItem::HardLink("leak", "../secret.txt")]);
        let error = extract_tar_gz(&archive, &dir.path().join("dest")).unwrap_err();
        assert!(error.contains("Unsafe link"), "{error}");
    }

    #[test]
    fn directory_entry_then_file_with_the_same_name_fails_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("clash.tar.gz");
        write_tar_gz(&archive, &[TarItem::Dir("a/"), TarItem::File("a", b"x")]);
        let dest = dir.path().join("dest");
        assert!(extract_tar_gz(&archive, &dest).is_err());
        assert!(dest.join("a").is_dir());
    }

    /// Creating symlinks needs Developer Mode or admin rights on Windows.
    fn can_symlink(dir: &Path) -> bool {
        let link = dir.join("probe-link");
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_file("x", &link).is_ok();
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink("x", &link).is_ok();
        let _ = fs::remove_file(&link);
        made
    }

    #[test]
    fn a_symlink_to_dot_unpacks_inside() {
        let dir = tempfile::tempdir().unwrap();
        if !can_symlink(dir.path()) {
            eprintln!("skipped: this account cannot create symlinks");
            return;
        }
        let archive = dir.path().join("dot.tar.gz");
        write_tar_gz(&archive, &[TarItem::Symlink("self", ".")]);
        let dest = dir.path().join("dest");
        extract_tar_gz(&archive, &dest).unwrap();
        assert_eq!(fs::read_link(dest.join("self")).unwrap(), Path::new("."));
    }

    /// Each link is checked lexically against its own entry path, but the
    /// entry path may itself go through an earlier link. `x -> .` makes
    /// `x/y` really live at `dest/y`, so `x/y -> ..` points at dest's parent.
    /// Nested real folders give more lexical budget (`d1/d2/l -> ../..`, then
    /// `d1/d2/l/m -> ../../..` lands at `dest/m` three levels up).
    ///
    /// Windows is not affected: tar creates file symlinks there, which cannot
    /// be traversed as folders, so the second entry fails. Reproduced on Linux
    /// (WSL) with tar 0.4.46 and this module's `unpack_tar`: `Ok(())`, and
    /// `dest/y -> ..` resolves to dest's parent.
    #[test]
    fn chained_symlinks_cannot_escape_dest() {
        let dir = tempfile::tempdir().unwrap();
        if !can_symlink(dir.path()) {
            eprintln!("skipped: this account cannot create symlinks");
            return;
        }
        let archive = dir.path().join("chain.tar.gz");
        write_tar_gz(
            &archive,
            &[TarItem::Symlink("x", "."), TarItem::Symlink("x/y", "..")],
        );
        let dest = dir.path().join("dest");
        let result = extract_tar_gz(&archive, &dest);
        let planted = fs::symlink_metadata(dest.join("y")).is_ok();
        assert!(
            result.is_err() && !planted,
            "extraction returned {result:?}; dest/y -> {:?} resolves to {:?} (outside {})",
            fs::read_link(dest.join("y")).ok(),
            fs::canonicalize(dest.join("y")).ok(),
            dest.display()
        );
    }
}

// ---------------------------------------------------------------------------
// download

mod download_helpers {
    use crate::download::{partial_path, verify_checksum};
    use std::path::Path;

    #[test]
    fn partial_path_for_odd_names() {
        assert_eq!(
            partial_path(Path::new("dir/ngrok")),
            Path::new("dir/ngrok.part")
        );
        assert_eq!(
            partial_path(Path::new("dir/a.tar.gz")),
            Path::new("dir/a.tar.gz.part")
        );
        assert_eq!(
            partial_path(Path::new("dir/.hidden")),
            Path::new("dir/.hidden.part")
        );
        assert_eq!(
            partial_path(Path::new("dir/model.v1.2.safetensors")),
            Path::new("dir/model.v1.2.safetensors.part")
        );
        assert_eq!(partial_path(Path::new("ไฟล์")), Path::new("ไฟล์.part"));
        // Never the destination itself.
        for dest in ["x", "x.part", "dir/x.part"] {
            assert_ne!(partial_path(Path::new(dest)), Path::new(dest));
        }
    }

    #[test]
    fn verify_checksum_rejects_near_misses() {
        let hash = "ab".repeat(32);
        assert!(verify_checksum("x", &hash, &format!("{hash} ")).is_err());
        assert!(verify_checksum("x", &hash, &hash[..63]).is_err());
        assert!(verify_checksum("x", &hash, "").is_err());
        assert!(verify_checksum("x", &hash, &format!("sha256:{hash}")).is_err());
        assert!(verify_checksum("x", &hash, &hash.to_uppercase()).is_ok());
    }
}

// ---------------------------------------------------------------------------
// fs_util

mod fs_util_edges {
    use super::*;
    use crate::fs_util::{atomic_write, replace_dir, write_private, ReplaceDirError};

    fn only_entry_is(dir: &Path, name: &str) {
        assert_eq!(
            listing(dir),
            vec![name.to_string()],
            "temp file left behind"
        );
    }

    #[test]
    fn atomic_write_empty_content_and_unicode_names() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("ตั้งค่า.json");
        atomic_write(&target, "").unwrap();
        assert_eq!(fs::metadata(&target).unwrap().len(), 0);
        atomic_write(&target, "ข้อมูล").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "ข้อมูล");
        only_entry_is(dir.path(), "ตั้งค่า.json");
    }

    #[test]
    fn atomic_write_into_a_missing_folder_fails_and_creates_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert!(atomic_write(&dir.path().join("missing/settings.json"), "x").is_err());
        assert!(listing(dir.path()).is_empty());
    }

    #[test]
    fn atomic_write_onto_a_read_only_file_keeps_state_consistent() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("ro.json");
        fs::write(&target, "old").unwrap();
        let mut permissions = fs::metadata(&target).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&target, permissions).unwrap();

        // Unix replaces the directory entry; Windows refuses to replace a
        // read-only file. Either way: old or new content, no temp file.
        match atomic_write(&target, "new") {
            Ok(()) => assert_eq!(fs::read_to_string(&target).unwrap(), "new"),
            Err(_) => assert_eq!(fs::read_to_string(&target).unwrap(), "old"),
        }
        only_entry_is(dir.path(), "ro.json");

        let mut permissions = fs::metadata(&target).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        let _ = fs::set_permissions(&target, permissions);
    }

    #[test]
    fn write_private_replaces_an_existing_world_readable_file() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("token");
        fs::write(&target, "old").unwrap();
        write_private(&target, "new").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "new");
        only_entry_is(dir.path(), "token");
    }

    #[test]
    fn concurrent_atomic_writes_never_leave_partial_content() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("shared.json");
        let contents: Vec<String> = (0..8).map(|i| i.to_string().repeat(4096)).collect();
        std::thread::scope(|scope| {
            for content in &contents {
                let target = target.clone();
                scope.spawn(move || {
                    // A losing rename on Windows may fail; that is acceptable.
                    let _ = atomic_write(&target, content);
                });
            }
        });
        let result = fs::read_to_string(&target).unwrap();
        assert!(contents.contains(&result), "torn write");
        only_entry_is(dir.path(), "shared.json");
    }

    #[test]
    fn replace_dir_when_staging_is_target_restores_the_target() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("php");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("php.exe"), "x").unwrap();
        let backup = dir.path().join("php.old");

        let result = replace_dir(&target, &target, &backup);
        assert!(matches!(result, Err(ReplaceDirError::MoveNew(_))));
        assert_eq!(fs::read(target.join("php.exe")).unwrap(), b"x");
        assert!(!backup.exists());
    }

    #[test]
    fn replace_dir_when_target_is_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path().join("new");
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("f"), "new").unwrap();
        let target = dir.path().join("target");
        fs::write(&target, "a file").unwrap();
        let backup = dir.path().join("target.old");

        replace_dir(&staging, &target, &backup).unwrap();
        assert_eq!(fs::read(target.join("f")).unwrap(), b"new");
        assert_eq!(fs::read(&backup).unwrap(), b"a file");
    }

    #[test]
    fn replace_dir_with_a_non_empty_backup_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path().join("new");
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("v"), "2").unwrap();
        let target = dir.path().join("target");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("v"), "1").unwrap();
        let backup = dir.path().join("target.old");
        fs::create_dir_all(&backup).unwrap();
        fs::write(backup.join("v"), "0").unwrap();

        let result = replace_dir(&staging, &target, &backup);
        assert!(matches!(result, Err(ReplaceDirError::MoveOld(_))));
        assert_eq!(fs::read(target.join("v")).unwrap(), b"1");
        assert_eq!(fs::read(staging.join("v")).unwrap(), b"2");
        assert_eq!(fs::read(backup.join("v")).unwrap(), b"0");
    }

    #[test]
    fn replace_dir_with_missing_staging_keeps_the_target() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("v"), "1").unwrap();
        let backup = dir.path().join("target.old");

        let result = replace_dir(&dir.path().join("missing"), &target, &backup);
        assert!(matches!(result, Err(ReplaceDirError::MoveNew(_))));
        assert_eq!(fs::read(target.join("v")).unwrap(), b"1");
        assert!(!backup.exists());
    }

    #[test]
    fn replace_dir_without_a_previous_target() {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path().join("new");
        fs::create_dir_all(&staging).unwrap();
        let target = dir.path().join("target");
        let backup = dir.path().join("target.old");
        replace_dir(&staging, &target, &backup).unwrap();
        assert!(target.is_dir());
        assert!(!staging.exists());
        assert!(!backup.exists());
    }
}

// ---------------------------------------------------------------------------
// runtime::downloader

mod downloader_edges {
    use super::*;
    use crate::runtime::downloader::install::{
        installed_database_matches, installed_php_version, is_php_installed,
        is_selected_database_installed, php_version_from_url,
    };
    use crate::runtime::downloader::read_marker_version;
    use crate::runtime::downloader::verify::{cached_archive_is_valid, check_archive_format};
    use crate::runtime::packages::PackageSelection;
    use sha2::Digest;

    #[test]
    fn php_version_from_odd_urls() {
        let v = |url: &str| php_version_from_url(url);
        assert_eq!(v(""), None);
        assert_eq!(v("https://x/"), None);
        assert_eq!(v("https://x/php-"), None);
        assert_eq!(v("https://x/php-8"), None);
        assert_eq!(v("https://x/php-8.5"), None);
        assert_eq!(v("https://x/php-8.5.x-Win32.zip"), None);
        assert_eq!(v("https://x/php-8..5-Win32.zip"), None);
        assert_eq!(v("https://x/php-8.5.1.2-Win32.zip"), None);
        assert_eq!(v("https://x/php-8.5.8.tar.gz"), None);
        assert_eq!(v("https://x/PHP-8.5.8-Win32.zip"), None);
        assert_eq!(v("https://x/php-v8.5.8-Win32.zip"), None);
        assert_eq!(v("php-8.5.8-Win32.zip").as_deref(), Some("8.5.8"));
        assert_eq!(
            v("https://x/php-8.5.8-fpm-linux-x86_64.tar.gz?token=1").as_deref(),
            Some("8.5.8")
        );
        assert_eq!(
            v("https://x/php-8.5.12-1-nts-Win32-vs17-x64.zip").as_deref(),
            Some("8.5.12-1")
        );
        assert_eq!(
            v("https://x/php-8.5.12-10-nts-Win32-vs17-x64.zip").as_deref(),
            Some("8.5.12-10")
        );
        // An empty rebuild part (`--`) is not a rebuild.
        assert_eq!(
            v("https://x/php-8.5.12--nts.zip").as_deref(),
            Some("8.5.12")
        );
        // Archived builds live one folder deeper; the file name decides.
        assert_eq!(
            v("https://windows.php.net/downloads/releases/archives/php-8.4.1-nts-Win32-vs17-x64.zip")
                .as_deref(),
            Some("8.4.1")
        );
        // A folder that looks like a PHP file does not count.
        assert_eq!(v("https://x/php-8.5.8-dir/"), None);
        // Huge numbers are digits, so they pass through as text (no overflow).
        let huge = "99999999999999999999999";
        assert_eq!(
            v(&format!("https://x/php-{huge}.0.0-Win32.zip")).as_deref(),
            Some(format!("{huge}.0.0").as_str())
        );
    }

    fn marker(dir: &Path, content: &[u8]) -> PathBuf {
        let path = dir.join("m_installed.txt");
        fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn marker_version_variants() {
        let dir = tempfile::tempdir().unwrap();
        let read = |content: &[u8]| read_marker_version(&marker(dir.path(), content));
        assert_eq!(
            read(b"version=1.2.3\r\ninstalled_at=x\r\n").as_deref(),
            Some("1.2.3")
        );
        assert_eq!(read(b"installed_at=x\nversion=2\n").as_deref(), Some("2"));
        assert_eq!(read(b"version=1\nversion=2\n").as_deref(), Some("1"));
        assert_eq!(read(b"version=").as_deref(), Some(""));
        assert_eq!(read(b"").as_deref(), None);
        assert_eq!(read(b"Version=1").as_deref(), None);
        assert_eq!(read(b"id=php-8.5\nversion=8.5.1").as_deref(), Some("8.5.1"));
        // Not UTF-8: unreadable as text, so no version (and no panic).
        assert_eq!(read(b"version=\xff\xfe").as_deref(), None);
        // A directory where the marker should be.
        let as_dir = dir.path().join("dir_installed.txt");
        fs::create_dir_all(&as_dir).unwrap();
        assert_eq!(read_marker_version(&as_dir), None);
    }

    fn selection(mysql: &str, postgresql: &str, engine: &str) -> PackageSelection {
        PackageSelection {
            mysql: mysql.to_string(),
            postgresql: postgresql.to_string(),
            database_engine: engine.to_string(),
            ..PackageSelection::default()
        }
    }

    #[test]
    fn database_line_matching_edges() {
        let dir = tempfile::tempdir().unwrap();
        let mysql_marker = dir.path().join("mysql_installed.txt");
        let pg_marker = dir.path().join("postgresql_installed.txt");
        let matches = |marker: &Path, version: &str, sel: &PackageSelection| {
            fs::write(marker, format!("version={version}\n")).unwrap();
            installed_database_matches(dir.path(), sel)
        };
        let my97 = selection("mysql-9.7", "postgresql-18", "mysql");
        assert!(matches(&mysql_marker, "9.7.4", &my97));
        assert!(matches(&mysql_marker, "9.7", &my97));
        assert!(!matches(&mysql_marker, "9.70.1", &my97));
        assert!(!matches(&mysql_marker, "9.7a", &my97));
        assert!(!matches(&mysql_marker, "19.7.1", &my97));
        assert!(!matches(&mysql_marker, "", &my97));
        assert!(!matches(&mysql_marker, "8.4.9", &my97));

        // An id without a release line cannot be compared: accepted.
        let bare = selection("mysql", "postgresql-18", "mysql");
        assert!(matches(&mysql_marker, "9.7.4", &bare));

        let pg18 = selection("mysql-9.7", "postgresql-18", "postgresql");
        assert!(matches(&pg_marker, "18.1", &pg18));
        assert!(matches(&pg_marker, "18", &pg18));
        assert!(!matches(&pg_marker, "180.1", &pg18));
        assert!(!matches(&pg_marker, "1.18", &pg18));
        // The MySQL marker does not count for a PostgreSQL selection.
        fs::write(&mysql_marker, "version=18.0.0").unwrap();
        fs::write(&pg_marker, "version=17.5").unwrap();
        assert!(!installed_database_matches(dir.path(), &pg18));
    }

    #[test]
    fn interrupted_database_install_is_not_installed() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("mysql_installed.txt"), "version=9.7.4").unwrap();
        assert!(is_selected_database_installed(dir.path(), false));
        fs::write(dir.path().join("mysql.installing"), "").unwrap();
        assert!(!is_selected_database_installed(dir.path(), false));
        // The other engine is unaffected by MySQL's sentinel and marker.
        assert!(!is_selected_database_installed(dir.path(), true));
        fs::create_dir_all(dir.path().join("postgresql/bin")).unwrap();
        fs::write(dir.path().join("postgresql/bin/postgres.exe"), "").unwrap();
        assert!(is_selected_database_installed(dir.path(), true));
    }

    #[test]
    fn php_marker_lookup_and_legacy_layout() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = dir.path();
        assert!(!is_php_installed(runtime, "php-8.5"));
        assert_eq!(installed_php_version(runtime, "php-8.5"), None);

        // Legacy layout: one PHP, shared marker, no php_versions folder.
        fs::write(runtime.join("php_installed.txt"), "version=8.3.1").unwrap();
        assert!(is_php_installed(runtime, "php-8.5"));
        assert_eq!(
            installed_php_version(runtime, "php-8.5").as_deref(),
            Some("8.3.1")
        );

        // Once php_versions exists, the shared marker no longer counts.
        fs::create_dir_all(runtime.join("php_versions")).unwrap();
        assert!(!is_php_installed(runtime, "php-8.5"));
        assert_eq!(installed_php_version(runtime, "php-8.5"), None);

        fs::write(
            runtime.join("php_versions").join("php-8.5_installed.txt"),
            "id=php-8.5\nversion=8.5.2\n",
        )
        .unwrap();
        assert!(is_php_installed(runtime, "php-8.5"));
        assert_eq!(
            installed_php_version(runtime, "php-8.5").as_deref(),
            Some("8.5.2")
        );
        assert!(!is_php_installed(runtime, "php-8.4"));
        // Prefix ids do not match another branch's marker.
        assert!(!is_php_installed(runtime, "php-8"));
    }

    #[test]
    fn archive_format_on_tiny_inputs() {
        assert!(check_archive_format("zip", b"", 0).is_err());
        assert!(check_archive_format("zip", b"PK", 3).is_err());
        assert!(check_archive_format("zip", b"PK\x03", 4).is_ok());
        assert!(check_archive_format("zip", b"", 100).is_err());
        assert!(check_archive_format("tar.gz", &[0x1f], 100).is_err());
        assert!(check_archive_format("gz", &[0x1f, 0x8b], 4).is_ok());
        assert!(check_archive_format("xz", &[0xFD, 0x37, 0x7A], 100).is_err());
        assert!(check_archive_format("xz", &[0xFD, 0x37, 0x7A, 0x58], 4).is_ok());
        // Adminer is a single PHP file: no size floor and no magic bytes.
        assert!(check_archive_format("php", b"", 0).is_ok());
        assert!(check_archive_format("php", b"<htm", 100).is_ok());
        // Case matters: extensions come lowercased from catalog URLs.
        assert!(check_archive_format("ZIP", b"<htm", 100).is_ok());
    }

    #[test]
    fn cached_archive_edge_files() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.zip");
        assert!(!cached_archive_is_valid(&missing, "zip", None));

        let empty = dir.path().join("empty.zip");
        File::create(&empty).unwrap();
        assert!(!cached_archive_is_valid(&empty, "zip", None));

        // A 3-byte file with ZIP magic is still too small.
        let tiny = dir.path().join("tiny.zip");
        fs::write(&tiny, b"PK\x03").unwrap();
        assert!(!cached_archive_is_valid(&tiny, "zip", None));

        // The checksum covers the magic bytes as well as the rest.
        let data = b"PK\x03\x04rest of the archive";
        let full = dir.path().join("full.zip");
        fs::write(&full, data).unwrap();
        let sum = hex::encode(sha2::Sha256::digest(data));
        assert!(cached_archive_is_valid(&full, "zip", Some(&sum)));
        assert!(cached_archive_is_valid(
            &full,
            "zip",
            Some(&sum.to_uppercase())
        ));
        let tail_only = hex::encode(sha2::Sha256::digest(&data[4..]));
        assert!(!cached_archive_is_valid(&full, "zip", Some(&tail_only)));
        assert!(!cached_archive_is_valid(&full, "zip", Some("")));

        // An empty adminer file passes the format check; only a pinned
        // checksum can reject it.
        let php = dir.path().join("adminer.php");
        File::create(&php).unwrap();
        assert!(cached_archive_is_valid(&php, "php", None));
        let empty_sum = hex::encode(sha2::Sha256::digest(b""));
        assert!(cached_archive_is_valid(&php, "php", Some(&empty_sum)));
        assert!(!cached_archive_is_valid(&php, "php", Some(&sum)));
    }
}

// ---------------------------------------------------------------------------
// runtime::locator

mod locator_edges {
    use super::*;
    use crate::runtime::locator::{folder_version, pick_versioned_binary};

    #[test]
    fn folder_version_parsing() {
        assert_eq!(folder_version("mysql-9.7.4-winx64"), vec![9, 7, 4]);
        assert_eq!(folder_version("mysql-9.7.40-winx64"), vec![9, 7, 40]);
        assert_eq!(folder_version("mysql"), Vec::<u64>::new());
        assert_eq!(folder_version("mysqlx"), Vec::<u64>::new());
        assert_eq!(folder_version("mysql-8.4-lts"), vec![8, 4]);
        assert_eq!(folder_version("mysql-08.4.1"), vec![8, 4, 1]);
        assert_eq!(folder_version("mysql-9.7.4rc1"), vec![9, 7]);
        assert_eq!(folder_version("mysql-9..7"), vec![9]);
        assert_eq!(
            folder_version("mysql-99999999999999999999.1"),
            Vec::<u64>::new()
        );
        assert_eq!(folder_version(""), Vec::<u64>::new());
        assert_eq!(folder_version("-"), Vec::<u64>::new());
        assert_eq!(
            folder_version("mariadb-12.0.2-linux-systemd-x86_64"),
            vec![12, 0, 2]
        );
    }

    fn make(dir: &Path, folder: &str, binary: &str) {
        let bin = dir.join(folder).join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join(binary), "").unwrap();
    }

    fn picked(dir: &Path, installed: Option<&str>) -> Option<String> {
        pick_versioned_binary(dir, "mysql", &["mysqld".to_string()], installed).map(|path| {
            path.parent()
                .unwrap()
                .parent()
                .unwrap()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
    }

    #[test]
    fn installed_version_needs_a_whole_version_match() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), "mysql-9.7.4-winx64", "mysqld");
        make(dir.path(), "mysql-9.7.40-winx64", "mysqld");
        assert_eq!(
            picked(dir.path(), Some("9.7.4")).as_deref(),
            Some("mysql-9.7.4-winx64")
        );
        assert_eq!(
            picked(dir.path(), Some("9.7.40")).as_deref(),
            Some("mysql-9.7.40-winx64")
        );
        // A marker with a release line only picks a folder of that line.
        assert!(picked(dir.path(), Some("9.7")).is_some());
        // An empty marker version means "unknown": newest wins.
        assert_eq!(
            picked(dir.path(), Some("")).as_deref(),
            Some("mysql-9.7.40-winx64")
        );
        assert_eq!(
            picked(dir.path(), Some("9.7.")).as_deref(),
            Some("mysql-9.7.40-winx64")
        );
    }

    #[test]
    fn folders_without_the_binary_or_version_are_handled() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(picked(dir.path(), None), None);
        assert_eq!(picked(&dir.path().join("missing"), None), None);
        // Versionless folder only: still found.
        make(dir.path(), "mysql", "mysqld");
        assert_eq!(picked(dir.path(), None).as_deref(), Some("mysql"));
        // A versioned folder beats the versionless one.
        make(dir.path(), "mysql-8.4.9-winx64", "mysqld");
        assert_eq!(
            picked(dir.path(), None).as_deref(),
            Some("mysql-8.4.9-winx64")
        );
        // A newer folder without the server binary is skipped.
        fs::create_dir_all(dir.path().join("mysql-9.9.9-winx64/bin")).unwrap();
        assert_eq!(
            picked(dir.path(), None).as_deref(),
            Some("mysql-8.4.9-winx64")
        );
        // A file (not a folder) with a matching name is skipped.
        fs::write(dir.path().join("mysql-10.0.0.zip"), "").unwrap();
        assert_eq!(
            picked(dir.path(), None).as_deref(),
            Some("mysql-8.4.9-winx64")
        );
        // A version that is too big to parse sorts as "no version".
        make(dir.path(), "mysql-99999999999999999999.0", "mysqld");
        assert_eq!(
            picked(dir.path(), None).as_deref(),
            Some("mysql-8.4.9-winx64")
        );
    }

    #[test]
    fn second_binary_name_is_accepted() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), "mariadb-11.4.2-linux", "mysqld");
        make(dir.path(), "mariadb-12.0.2-linux", "mariadbd");
        let path = pick_versioned_binary(
            dir.path(),
            "mariadb",
            &["mariadbd".to_string(), "mysqld".to_string()],
            Some("11.4.2"),
        )
        .unwrap();
        assert!(path.ends_with(Path::new("mariadb-11.4.2-linux/bin/mysqld")));
    }
}

// ---------------------------------------------------------------------------
// runtime::php_catalog

mod php_catalog_edges {
    use crate::runtime::php_catalog::{is_newer_version, version_key};

    #[test]
    fn version_keys_for_odd_strings() {
        assert_eq!(version_key(""), vec![0]);
        assert_eq!(version_key("8"), vec![8]);
        assert_eq!(version_key("8.5"), vec![8, 5]);
        assert_eq!(version_key("8.5.x"), vec![8, 5, 0]);
        assert_eq!(version_key("08.5.1"), vec![8, 5, 1]);
        assert_eq!(version_key("8.5.12-1"), vec![8, 5, 12]);
        assert_eq!(version_key("v3.1"), vec![0, 1]);
    }

    #[test]
    fn newer_version_comparisons() {
        assert!(is_newer_version("8.10.0", "8.9.9"));
        assert!(!is_newer_version("8.9.9", "8.10.0"));
        assert!(is_newer_version("8.5.13", "8.5.12-1"));
        assert!(!is_newer_version("8.5.12", "8.5.12"));
        assert!(!is_newer_version("08.5.1", "8.5.1"));
        // Rebuild suffixes are ignored by design.
        assert!(!is_newer_version("8.5.12-2", "8.5.12-1"));
        assert!(!is_newer_version("8.5.12-1", "8.5.12"));
        assert!(!is_newer_version("", ""));
        assert!(!is_newer_version("", "8.5.1"));
        assert!(is_newer_version("9", "8.99.99"));
    }
}

// ---------------------------------------------------------------------------
// tunnel

mod tunnel_edges {
    use super::*;
    use crate::tunnel::install::{extract_ngrok_zip, ngrok_executable_name, ngrok_platform};
    use crate::tunnel::{extract_ngrok_error, extract_ngrok_url, logfmt_value};

    #[test]
    fn ngrok_platform_for_unknown_platforms() {
        assert!(ngrok_platform("windows", "x86").is_err());
        assert!(ngrok_platform("freebsd", "x86_64").is_err());
        assert!(ngrok_platform("", "").is_err());
        assert!(ngrok_platform("Windows", "x86_64").is_err());
        assert_eq!(ngrok_platform("linux", "aarch64").unwrap(), "linux-arm64");
    }

    #[test]
    fn extract_ngrok_zip_edges() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("ngrok.part");

        let empty = dir.path().join("empty.zip");
        File::create(&empty).unwrap();
        assert!(extract_ngrok_zip(&empty, &target).is_err());
        assert!(!target.exists());

        let nested = dir.path().join("nested.zip");
        let name = format!("ngrok-v3/{}", ngrok_executable_name());
        write_zip(&nested, &[(name.as_str(), b"bin")]);
        let error = extract_ngrok_zip(&nested, &target).unwrap_err();
        assert!(error.contains("not found"), "{error}");
        assert!(!target.exists());

        let good = dir.path().join("good.zip");
        write_zip(
            &good,
            &[("README", b"x"), (ngrok_executable_name(), b"bin")],
        );
        assert!(extract_ngrok_zip(&good, &dir.path().join("missing/ngrok")).is_err());
        extract_ngrok_zip(&good, &target).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"bin");
    }

    #[test]
    fn logfmt_value_field_boundaries() {
        assert_eq!(logfmt_value("url=a", "url"), Some("a"));
        assert_eq!(logfmt_value("xurl=a url=b", "url"), Some("b"));
        assert_eq!(logfmt_value("url=", "url"), Some(""));
        assert_eq!(logfmt_value("url=\"\"", "url"), Some(""));
        assert_eq!(
            logfmt_value("url=\"unterminated", "url"),
            Some("unterminated")
        );
        assert_eq!(logfmt_value("a=1 b=2", "url"), None);
        assert_eq!(logfmt_value("url=a url=b", "url"), Some("a"));
        assert_eq!(logfmt_value("k=ไทย x=1", "k"), Some("ไทย"));
        assert_eq!(logfmt_value("k=\"ไทย ข้อมูล\"", "k"), Some("ไทย ข้อมูล"));
    }

    #[test]
    fn started_tunnel_url_edges() {
        let line = |url: &str| format!(r#"lvl=info msg="started tunnel" obj=tunnels url={url}"#);
        assert_eq!(extract_ngrok_url(&line("http://a.ngrok.app")), None);
        assert_eq!(extract_ngrok_url(&line("")), None);
        assert_eq!(extract_ngrok_url(&line("HTTPS://a.ngrok.app")), None);
        assert_eq!(
            extract_ngrok_url(&line("https://a.ngrok.app")).as_deref(),
            Some("https://a.ngrok.app")
        );
        // A different message that merely contains the text.
        let other = r#"lvl=info msg="started tunnel again" url=https://x.example"#;
        assert_eq!(extract_ngrok_url(other), None);
        let unquoted = "lvl=info msg=started url=https://x.example";
        assert_eq!(extract_ngrok_url(unquoted), None);
        // Two url fields: the first wins.
        let two = r#"msg="started tunnel" url=https://a.ngrok.app url=https://b.example"#;
        assert_eq!(
            extract_ngrok_url(two).as_deref(),
            Some("https://a.ngrok.app")
        );
        // A msg key glued to another key does not count.
        let glued = r#"lvl=info xmsg="started tunnel" url=https://x.example"#;
        assert_eq!(extract_ngrok_url(glued), None);
    }

    /// logfmt quotes values with spaces; ` url=` inside such a value is text,
    /// not a field.
    #[test]
    fn a_url_inside_a_quoted_value_is_not_the_url_field() {
        let line = r#"lvl=info msg="started tunnel" obj=tunnels name="demo url=https://evil.example" url=https://real.ngrok-free.app"#;
        assert_eq!(
            extract_ngrok_url(line).as_deref(),
            Some("https://real.ngrok-free.app")
        );
    }

    /// logfmt escapes `"` inside quoted values as `\"`.
    #[test]
    fn escaped_quotes_do_not_end_a_quoted_value() {
        let line = r#"lvl=eror msg="session closing" err="invalid domain \"my.example\" for this account" next=1"#;
        assert_eq!(
            logfmt_value(line, "err"),
            Some(r#"invalid domain \"my.example\" for this account"#)
        );
    }

    #[test]
    fn error_extraction_edges() {
        assert_eq!(extract_ngrok_error(""), None);
        assert_eq!(extract_ngrok_error("   "), None);
        assert_eq!(
            extract_ngrok_error("ERROR:  bad thing ").as_deref(),
            Some("bad thing")
        );
        // err=nil falls back to the whole line.
        let nil = "lvl=eror msg=x err=nil";
        assert_eq!(extract_ngrok_error(nil).as_deref(), Some(nil));
        // An empty quoted err falls back to the whole line too.
        let empty = r#"lvl=crit msg=x err="""#;
        assert_eq!(extract_ngrok_error(empty).as_deref(), Some(empty));
        // Error codes are matched case-insensitively.
        let token = "lvl=eror err=\"err_ngrok_105\"";
        assert!(extract_ngrok_error(token).unwrap().contains("authtoken"));
        let busy = "ERR_NGROK_108 already online";
        assert!(extract_ngrok_error(busy)
            .unwrap()
            .contains("already online"));
        // Not errors.
        assert_eq!(extract_ngrok_error("lvl=info msg=\"errors: 0\""), None);
        assert_eq!(extract_ngrok_error("lvl=warn msg=x err=boom"), None);
    }
}

// ---------------------------------------------------------------------------
// xdebug

mod xdebug_edges {
    use super::*;
    use crate::xdebug::{file_version, find_extension};

    #[test]
    fn file_version_from_odd_names() {
        let v = |name: &str| file_version(Path::new(name));
        assert_eq!(v("php_xdebug.dll"), Vec::<u64>::new());
        assert_eq!(v("xdebug.so"), Vec::<u64>::new());
        assert_eq!(v("php_xdebug-3.4.5-8.4-ts-vs17-x86_64.dll"), vec![3, 4, 5]);
        assert_eq!(v("xdebug-3.4.5.so"), vec![3, 4, 5]);
        assert_eq!(v("php_xdebug-3.5.0alpha1-8.5-nts.dll"), vec![3, 5]);
        assert_eq!(v("php_xdebug--8.4.dll"), Vec::<u64>::new());
        assert_eq!(
            v("php_xdebug-99999999999999999999-8.4.dll"),
            Vec::<u64>::new()
        );
        assert_eq!(v(""), Vec::<u64>::new());
        assert_eq!(v("/"), Vec::<u64>::new());
    }

    #[test]
    fn find_extension_edges() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(find_extension(&dir.path().join("missing")), None);

        let (exact, long, upper) = if cfg!(windows) {
            (
                "php_xdebug.dll",
                "php_xdebug-3.4.5-8.4-nts-vs17-x86_64.dll",
                "PHP_XDEBUG-3.5.0-8.4-NTS-VS17-X86_64.DLL",
            )
        } else {
            ("xdebug.so", "xdebug-3.4.5.so", "XDEBUG-3.5.0.SO")
        };
        // A folder named like the extension is not the extension.
        fs::create_dir_all(dir.path().join(exact)).unwrap();
        assert_eq!(find_extension(dir.path()), None);

        // Unrelated or near-miss names.
        fs::write(dir.path().join("php_xdebug.dll.bak"), "").unwrap();
        fs::write(dir.path().join("xdebug.so.disabled"), "").unwrap();
        fs::write(dir.path().join("php_opcache.dll"), "").unwrap();
        assert_eq!(find_extension(dir.path()), None);

        fs::write(dir.path().join(long), "").unwrap();
        assert_eq!(find_extension(dir.path()), Some(dir.path().join(long)));
        fs::write(dir.path().join(upper), "").unwrap();
        assert_eq!(find_extension(dir.path()), Some(dir.path().join(upper)));
    }
}
