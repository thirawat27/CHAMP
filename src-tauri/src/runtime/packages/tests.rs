use super::catalog::*;
use super::*;
use crate::runtime::platform::Platform;

#[test]
fn empty_version_lists_are_not_a_usable_catalog() {
    let mut config = embedded_default_runtime_config();
    assert!(config_has_every_package(&config));

    config.binaries.php.versions.clear();
    assert!(!config_has_every_package(&config));
}

#[test]
fn path_segments_reject_anything_that_could_leave_a_folder() {
    for safe in ["php-8.5", "8.5.12-1", "custom_build"] {
        assert!(is_safe_path_segment(safe), "{safe}");
    }
    for unsafe_value in [
        "", ".", "..", "../..", "a/b", "a\\b", "C:", "php-8.5.", "a b",
    ] {
        assert!(!is_safe_path_segment(unsafe_value), "{unsafe_value}");
    }
}

#[test]
fn selection_with_traversal_in_php_id_is_refused() {
    let mut selection = PackageSelection::default();
    assert!(selection.validate_path_ids().is_ok());

    selection.php = "../../..".to_string();
    assert!(selection.validate_path_ids().is_err());
}

fn pinned(version: VersionInfo) -> VersionInfo {
    VersionInfo {
        checksums: Checksums {
            windows_x64: Some("abc".to_string()),
            ..Checksums::default()
        },
        ..version
    }
}

#[test]
fn refresh_keeps_the_checksum_of_an_unchanged_release() {
    let mut versions = vec![pinned(mysql_version("9.7.4")), mysql_version("8.4.1")];

    let changed = replace_version_list(
        &mut versions,
        vec![mysql_version("9.7.4"), mysql_version("8.4.13")],
    );

    assert!(changed);
    assert_eq!(versions[0].checksums.windows_x64.as_deref(), Some("abc"));
}

#[test]
fn refresh_does_not_reuse_a_checksum_for_a_new_release() {
    let mut versions = vec![pinned(mysql_version("9.7.4"))];

    replace_version_list(&mut versions, vec![mysql_version("9.7.5")]);

    assert_eq!(versions[0].checksums.windows_x64, None);
}

#[test]
fn database_tool_refresh_keeps_the_checksum_of_an_unchanged_release() {
    let mut pinned_tool = phpmyadmin_version("5.2.3");
    pinned_tool.checksum = Some("abc".to_string());
    let mut versions = vec![pinned_tool, phpmyadmin_version("5.1.0")];

    replace_database_tool(&mut versions, "phpmyadmin", phpmyadmin_version("5.2.3"));

    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].checksum.as_deref(), Some("abc"));
}

#[test]
fn mysql_archive_url_maps_downloads_to_archives() {
    assert_eq!(
        mysql_archive_url("https://cdn.mysql.com/Downloads/MySQL-9.7/mysql-9.7.1-winx64.zip")
            .as_deref(),
        Some("https://cdn.mysql.com/archives/mysql-9.7/mysql-9.7.1-winx64.zip")
    );
    assert_eq!(
        mysql_archive_url("https://cdn.mysql.com/archives/mysql-9.7/mysql-9.7.1-winx64.zip"),
        None
    );
}

#[test]
fn version_after_marker_accepts_plausible() {
    assert_eq!(
        version_after_marker("downloads of PHP 8.4.3 now", "downloads of PHP "),
        Some("8.4.3".to_string())
    );
}

#[test]
fn version_after_marker_rejects_implausible() {
    // A lone "0" after the marker (no dot) must not be accepted.
    assert_eq!(version_after_marker("release 0 build", "release "), None);

    // A bare year "2024" (no dot) must not be accepted.
    assert_eq!(
        version_after_marker("copyright 2024 vendor", "copyright "),
        None
    );

    // Marker present but followed by non-version garbage.
    assert_eq!(
        version_after_marker("version: none here", "version: "),
        None
    );
}

#[test]
fn adminer_version_ignores_digits_in_page_css() {
    let page = "<style>body { font: 13px/1.25 Verdana; }</style>\
                    <a href=\"../#download\" target=\"_blank\">6.2.0</a>";
    assert_eq!(
        version_after_marker(page, ADMINER_VERSION_MARKER),
        Some("6.2.0".to_string())
    );
    // Page wording changed: no marker means no version, never a CSS number.
    assert_eq!(
        version_after_marker("<style>font: 13px/1.25</style>", ADMINER_VERSION_MARKER),
        None
    );
}

#[test]
fn phpmyadmin_version_ignores_svg_numbers() {
    let page = "<title>Downloads · phpMyAdmin</title><path d=\"M11 6.5a.5.5\"/>\
                    <a href=\"https://files.phpmyadmin.net/phpMyAdmin/5.2.3/phpMyAdmin-5.2.3.zip\">";
    assert_eq!(
        version_after_marker(page, PHPMYADMIN_VERSION_MARKER),
        Some("5.2.3".to_string())
    );
}

#[test]
fn replace_database_tool_keeps_a_single_current_release() {
    let mut versions = vec![
        phpmyadmin_version("5.2.3"),
        adminer_version("5.4.2"),
        adminer_version("1.25"),
    ];

    assert!(replace_database_tool(
        &mut versions,
        "adminer",
        adminer_version("6.2.0")
    ));
    let adminers: Vec<_> = versions
        .iter()
        .filter(|v| v.id.starts_with("adminer"))
        .collect();
    assert_eq!(adminers.len(), 1);
    assert_eq!(adminers[0].version, "6.2.0");
    assert!(versions.iter().any(|v| v.id == "phpmyadmin-5.2"));

    // Same release again is a no-op.
    assert!(!replace_database_tool(
        &mut versions,
        "adminer",
        adminer_version("6.2.0")
    ));
}

#[test]
fn engine_and_manager_are_reconciled() {
    let legacy = |tool: &str| PackageSelection {
        php: "php-8.5".into(),
        mysql: "mysql-9.7".into(),
        postgresql: "postgresql-18".into(),
        phpmyadmin: tool.into(),
        database_engine: String::new(),
    };
    // Old settings: Adminer meant PostgreSQL, phpMyAdmin meant MySQL.
    assert!(legacy("adminer-6.2").normalized().is_postgresql());
    assert!(!legacy("phpmyadmin-5.2").normalized().is_postgresql());

    // Adminer also works with MySQL when MySQL is chosen explicitly.
    let mut mysql_adminer = legacy("adminer-6.2");
    mysql_adminer.database_engine = "mysql".into();
    assert!(!mysql_adminer.normalized().is_postgresql());

    // phpMyAdmin cannot serve PostgreSQL, so the manager moves to Adminer.
    let mut pg_phpmyadmin = legacy("phpmyadmin-5.2");
    pg_phpmyadmin.database_engine = "postgresql".into();
    assert!(pg_phpmyadmin.normalized().tool_is_adminer());
}

#[test]
fn stale_database_tool_id_resolves_to_current_release() {
    let tool = |id: &str| PhpMyAdminPackage {
        id: id.to_string(),
        version: String::new(),
        display_name: String::new(),
        url: String::new(),
        eol: false,
        lts: false,
        recommended: false,
    };
    let catalog = [tool("phpmyadmin-5.2"), tool("adminer-6.2")];

    assert_eq!(resolve_tool_id_in("adminer-5.4", &catalog), "adminer-6.2");
    assert_eq!(resolve_tool_id_in("adminer-6.2", &catalog), "adminer-6.2");
    assert_eq!(
        resolve_tool_id_in("phpmyadmin-4.9", &catalog),
        "phpmyadmin-5.2"
    );
    // No catalog match: the id is left alone.
    assert_eq!(resolve_tool_id_in("adminer-5.4", &[]), "adminer-5.4");
}

#[test]
fn is_plausible_version_basic_cases() {
    // Valid versions.
    assert!(is_plausible_version("8.4.3"));
    assert!(is_plausible_version("17.10"));
    assert!(is_plausible_version("1.0"));

    // No dot.
    assert!(!is_plausible_version("2024"));
    assert!(!is_plausible_version("8"));

    // Zero / out-of-range major.
    assert!(!is_plausible_version("0.1"));
    assert!(!is_plausible_version("100.1"));

    // Empty segment.
    assert!(!is_plausible_version("8..3"));
    assert!(!is_plausible_version("8."));

    // Too long.
    assert!(!is_plausible_version("1.2345678901234"));

    // Non-digit segment.
    assert!(!is_plausible_version("8.4a"));
}

// ---------------------------------------------------------------------------
// Upstream refresh: parsers, planning, and merging (fixtures, no network)
// ---------------------------------------------------------------------------

/// Shape of `api.github.com/repos/mysql/mysql-server/git/matching-refs/tags/mysql-`.
const MYSQL_REFS: &str = r#"[
  {"ref": "refs/tags/mysql-5.7.44", "object": {"sha": "a", "type": "commit"}},
  {"ref": "refs/tags/mysql-8.4.0-fc40", "object": {"sha": "b", "type": "commit"}},
  {"ref": "refs/tags/mysql-8.4.1-labs-mrs8-preview-release", "object": {"sha": "c", "type": "commit"}},
  {"ref": "refs/tags/mysql-8.4.9", "object": {"sha": "d", "type": "commit"}},
  {"ref": "refs/tags/mysql-8.4.10", "object": {"sha": "e", "type": "commit"}},
  {"ref": "refs/tags/mysql-8.4.13", "object": {"sha": "f", "type": "commit"}},
  {"ref": "refs/tags/mysql-8.4.13.1", "object": {"sha": "g", "type": "commit"}},
  {"ref": "refs/tags/mysql-9.5.2-respin", "object": {"sha": "h", "type": "commit"}},
  {"ref": "refs/tags/mysql-9.6.0", "object": {"sha": "i", "type": "commit"}},
  {"ref": "refs/tags/mysql-9.6.1", "object": {"sha": "j", "type": "commit"}},
  {"ref": "refs/tags/mysql-9.7.2", "object": {"sha": "k", "type": "commit"}},
  {"ref": "refs/tags/mysql-9.7.4", "object": {"sha": "l", "type": "commit"}},
  {"ref": "refs/tags/mysql-9.7.4.1", "object": {"sha": "m", "type": "commit"}},
  {"ref": "refs/tags/mysql-26.7.0", "object": {"sha": "n", "type": "commit"}},
  {"ref": "refs/tags/mysql-26.10.0", "object": {"sha": "o", "type": "commit"}},
  {"ref": "refs/tags/mysql-cluster-26.10.0.1", "object": {"sha": "p", "type": "commit"}},
  {"ref": "refs/tags/mysql-../../evil.1", "object": {"sha": "q", "type": "commit"}}
]"#;

#[test]
fn mysql_tags_group_into_release_lines_newest_first() {
    let releases = mysql_releases_from_refs(MYSQL_REFS);
    assert_eq!(
        releases.get("8.4").unwrap(),
        &["8.4.13.1", "8.4.13", "8.4.10", "8.4.9"]
    );
    assert_eq!(releases.get("9.7").unwrap(), &["9.7.4.1", "9.7.4", "9.7.2"]);
    assert_eq!(releases.get("26.10").unwrap(), &["26.10.0"]);
    // Respins, previews, cluster tags, and junk are not releases.
    assert!(!releases.contains_key("9.5"));
    assert!(releases.keys().all(|line| is_safe_path_segment(line)));
}

#[test]
fn malformed_mysql_tag_answers_give_no_releases() {
    for page in [
        "",
        "<html>Technical Difficulties</html>",
        r#"{"message": "API rate limit exceeded"}"#,
        r#"[{"ref": 5}, {"no_ref": "refs/tags/mysql-9.7.4"}]"#,
    ] {
        assert!(mysql_releases_from_refs(page).is_empty(), "{page}");
    }
}

/// Shape of `https://endoflife.date/api/v1/products/mysql` (trimmed).
const MYSQL_LIFECYCLE: &str = r#"{"result": {"name": "mysql", "releases": [
  {"name": "26.10", "isLts": false, "isEol": false},
  {"name": "26.7", "isLts": false, "isEol": true},
  {"name": "9.7", "isLts": true, "isEol": false},
  {"name": "9.6", "isLts": false, "isEol": true},
  {"name": "8.4", "isLts": true, "isEol": false},
  {"name": "8.0", "isLts": true, "isEol": true},
  {"name": "../x", "isLts": true, "isEol": false},
  {"name": "9", "isLts": true, "isEol": false},
  {"name": "5.7", "isLts": "yes", "isEol": false}
]}}"#;

#[test]
fn mysql_lts_lines_are_supported_lts_releases_only() {
    assert_eq!(mysql_lts_lines(MYSQL_LIFECYCLE), ["9.7", "8.4"]);
    for page in ["", "{}", "[]", r#"{"result": {"releases": {}}}"#, "<html>"] {
        assert!(mysql_lts_lines(page).is_empty(), "{page}");
    }
}

#[test]
fn mysql_plan_offers_lts_lines_and_kept_selection_only() {
    let releases = mysql_releases_from_refs(MYSQL_REFS);
    let known = embedded_default_runtime_config().binaries.mysql.versions;
    let lts = mysql_lts_lines(MYSQL_LIFECYCLE);

    let plan = plan_mysql_lines(&releases, &lts, &known, &["mysql-9.6".to_string()]);
    let ids: Vec<&str> = plan.iter().map(|line| line.id.as_str()).collect();
    // The newest line, 26.10, is an innovation release: not offered.
    assert_eq!(ids, ["mysql-9.7", "mysql-9.6", "mysql-8.4"]);
    assert_eq!(plan[0].candidates, ["9.7.4.1", "9.7.4", "9.7.2"]);
    assert_eq!(plan[2].candidates, ["8.4.13.1", "8.4.13", "8.4.10"]);
}

#[test]
fn mysql_plan_without_lifecycle_answer_uses_known_lts_lines() {
    let releases = mysql_releases_from_refs(MYSQL_REFS);
    let known = embedded_default_runtime_config().binaries.mysql.versions;
    assert!(
        known.iter().all(|info| info.lts),
        "embedded MySQL lines are LTS"
    );
    let plan = plan_mysql_lines(&releases, &[], &known, &[]);
    let ids: Vec<&str> = plan.iter().map(|line| line.id.as_str()).collect();
    assert!(!ids.contains(&"mysql-26.10"), "{ids:?}");
    assert!(ids.contains(&"mysql-8.4"), "{ids:?}");
}

#[test]
fn mysql_plan_keeps_a_known_line_upstream_no_longer_lists() {
    let mut releases = mysql_releases_from_refs(MYSQL_REFS);
    releases.remove("8.4");
    let known = embedded_default_runtime_config().binaries.mysql.versions;
    let plan = plan_mysql_lines(&releases, &[], &known, &["../../x".to_string()]);
    let line = plan.iter().find(|line| line.id == "mysql-8.4").unwrap();
    assert!(line.candidates.is_empty());
    assert!(plan.iter().all(|line| is_safe_path_segment(&line.id)));
}

/// Shape of `https://www.postgresql.org/versions.json`.
const POSTGRESQL_VERSIONS: &str = r#"[
  {"current": false, "eolDate": "2021-11-11", "latestMinor": "24", "major": "9.6", "supported": false},
  {"current": false, "eolDate": "2026-11-12", "latestMinor": "25", "major": "14", "supported": false},
  {"current": false, "eolDate": "2027-11-11", "latestMinor": "20", "major": "15", "supported": true},
  {"current": false, "eolDate": "2028-11-09", "latestMinor": "16", "major": "16", "supported": true},
  {"current": false, "eolDate": "2029-11-08", "latestMinor": "12", "major": "17", "supported": true},
  {"current": false, "eolDate": "2030-11-14", "latestMinor": "7", "major": "18", "supported": true},
  {"current": true, "eolDate": "2031-11-19", "latestMinor": "0", "major": "19", "supported": true}
]"#;

#[test]
fn postgresql_majors_come_from_versions_json() {
    let majors = postgresql_majors(POSTGRESQL_VERSIONS);
    assert_eq!(
        majors.len(),
        6,
        "9.6 has no single-number major and is skipped"
    );
    assert!(majors.contains(&PostgresMajor {
        major: 18,
        latest_minor: 7,
        supported: true
    }));
    assert!(!majors.iter().find(|m| m.major == 14).unwrap().supported);

    for page in [
        "",
        "<html></html>",
        r#"{"major": "18"}"#,
        r#"[{"major": "x"}]"#,
    ] {
        assert!(postgresql_majors(page).is_empty(), "{page}");
    }
}

#[test]
fn postgresql_plan_offers_newest_supported_majors_and_kept_selection() {
    let majors = postgresql_majors(POSTGRESQL_VERSIONS);
    let plan = plan_postgresql_lines(
        &majors,
        &["postgresql-15".to_string(), "postgresql-18".to_string()],
    );
    let ids: Vec<&str> = plan.iter().map(|line| line.id.as_str()).collect();
    assert_eq!(ids.len(), POSTGRESQL_MAJORS_OFFERED + 1);
    assert_eq!(
        ids,
        [
            "postgresql-19",
            "postgresql-18",
            "postgresql-17",
            "postgresql-15"
        ]
    );
    assert_eq!(plan[0].candidates, ["19.0"]);
    assert_eq!(plan[1].candidates, ["18.7", "18.6", "18.5"]);

    // A kept major upstream does not list has nothing to try.
    let plan = plan_postgresql_lines(&majors, &["postgresql-12".to_string()]);
    assert!(plan
        .iter()
        .any(|line| line.id == "postgresql-12" && line.candidates.is_empty()));
}

#[test]
fn database_merge_takes_found_lines_and_keeps_unresolved_known_ones() {
    let mut versions = embedded_default_runtime_config().binaries.mysql.versions;
    let known_84 = versions
        .iter()
        .find(|v| v.id == "mysql-8.4")
        .unwrap()
        .clone();

    // A user kept the 26.10 innovation line: it stays offered, but the
    // default for a new install is still the newest LTS line.
    let changed = merge_database_lines(
        &mut versions,
        vec![
            LineResult::Found(Box::new(mysql_version("26.10.0"))),
            LineResult::Found(Box::new(mysql_version("9.7.4.1"))),
            LineResult::Unresolved("mysql-8.4".to_string()),
            LineResult::Unresolved("mysql-5.0".to_string()),
        ],
        mysql_default,
    );

    assert!(changed);
    let summary: Vec<(&str, &str, bool, bool)> = versions
        .iter()
        .map(|v| (v.id.as_str(), v.version.as_str(), v.selected, v.lts))
        .collect();
    assert_eq!(
        summary,
        [
            ("mysql-26.10", "26.10.0", false, false),
            ("mysql-9.7", "9.7.4.1", true, true),
            ("mysql-8.4", known_84.version.as_str(), false, true),
        ]
    );
    // Same answer again changes nothing.
    let again = versions.clone();
    assert!(!merge_database_lines(
        &mut versions,
        vec![
            LineResult::Found(Box::new(mysql_version("26.10.0"))),
            LineResult::Found(Box::new(mysql_version("9.7.4.1"))),
            LineResult::Unresolved("mysql-8.4".to_string()),
        ],
        mysql_default,
    ));
    assert_eq!(versions.len(), again.len());
}

#[test]
fn postgresql_default_skips_a_major_without_a_minor_release() {
    let mut versions = Vec::new();
    merge_database_lines(
        &mut versions,
        vec![
            LineResult::Found(Box::new(postgresql_version("19.0"))),
            LineResult::Found(Box::new(postgresql_version("18.7"))),
            LineResult::Found(Box::new(postgresql_version("17.12"))),
        ],
        postgresql_default,
    );
    let selected: Vec<&str> = versions
        .iter()
        .filter(|v| v.selected)
        .map(|v| v.version.as_str())
        .collect();
    assert_eq!(selected, ["18.7"]);

    // Only brand-new majors: the newest is still the default.
    let mut only_new = Vec::new();
    merge_database_lines(
        &mut only_new,
        vec![LineResult::Found(Box::new(postgresql_version("19.0")))],
        postgresql_default,
    );
    assert!(only_new[0].selected);
}

#[test]
fn first_release_of_a_line() {
    for (version, parts) in [
        ("8.6.0", 2),
        ("19.0", 1),
        ("2.12.0", 2),
        ("8.6", 2),
        ("x.y.z", 2),
    ] {
        assert!(is_first_release(version, parts), "{version}");
    }
    for (version, parts) in [("8.5.13", 2), ("18.7", 1), ("2.11.9", 2), ("9.7.0.1", 2)] {
        assert!(!is_first_release(version, parts), "{version}");
    }
}

#[test]
fn database_merge_with_nothing_usable_keeps_the_catalog() {
    let mut versions = embedded_default_runtime_config()
        .binaries
        .postgresql
        .versions;
    let before = versions.len();
    assert!(!merge_database_lines(
        &mut versions,
        vec![],
        postgresql_default
    ));
    assert!(!merge_database_lines(
        &mut versions,
        vec![LineResult::Unresolved("postgresql-9".to_string())],
        postgresql_default,
    ));
    assert_eq!(versions.len(), before);
}

#[test]
fn a_component_upstream_did_not_answer_keeps_its_last_known_entries() {
    let embedded = embedded_default_runtime_config();

    // Nothing answered: the catalog (override, else embedded) is used as is.
    let mut config = embedded.clone();
    assert!(!apply_upstream(&mut config, Upstream::default()));
    assert_eq!(
        serde_json::to_value(&config).unwrap(),
        serde_json::to_value(&embedded).unwrap()
    );

    // Only Caddy answered: Caddy moves, everything else stays.
    let mut config = embedded.clone();
    let upstream = Upstream {
        caddy: Some(caddy_release(
            "2.99.1",
            Platform::current(),
            &"a".repeat(64),
        )),
        ..Upstream::default()
    };
    assert!(apply_upstream(&mut config, upstream));
    assert_eq!(config.binaries.caddy.versions[0].version, "2.99.1");
    assert_eq!(
        serde_json::to_value(&config.binaries.mysql).unwrap(),
        serde_json::to_value(&embedded.binaries.mysql).unwrap()
    );
    assert_eq!(
        serde_json::to_value(&config.binaries.phpmyadmin).unwrap(),
        serde_json::to_value(&embedded.binaries.phpmyadmin).unwrap()
    );
}

#[test]
fn caddy_urls_match_the_release_asset_names() {
    let platform = Platform::current();
    let info = caddy_release("2.11.9", platform, &"b".repeat(64));
    let url = platform_url(&info.urls, platform).unwrap();
    assert!(url.starts_with("https://github.com/caddyserver/caddy/releases/download/v2.11.9/"));
    assert!(url.ends_with(&caddy_asset_name("2.11.9", platform)));
    assert_eq!(info.checksums.for_platform(platform), Some("b".repeat(64)));
    // Only this platform's digest was looked up.
    let set = serde_json::to_value(&info.checksums)
        .unwrap()
        .as_object()
        .unwrap()
        .values()
        .filter(|value| !value.is_null())
        .count();
    assert_eq!(set, 1);
}

#[test]
fn an_upstream_checksum_wins_and_a_known_one_fills_gaps() {
    let platform = Platform::current();
    let mut versions = vec![caddy_version("2.11.9")];
    // Upstream now supplies a digest for the same release: it is stored.
    assert!(replace_versions(
        &mut versions,
        caddy_release("2.11.9", platform, &"c".repeat(64))
    ));
    assert_eq!(
        versions[0].checksums.for_platform(platform),
        Some("c".repeat(64))
    );
    // A later answer without a digest for the same release keeps the known one.
    assert!(!replace_versions(&mut versions, caddy_version("2.11.9")));
    assert_eq!(
        versions[0].checksums.for_platform(platform),
        Some("c".repeat(64))
    );
}

#[test]
fn sha256_sidecar_files_are_parsed_strictly() {
    let hash = "ead0bbc27fb678fa24dcf86b738981323042abd073c744103bf7f3aed23f9a33";
    let file = "postgresql-18.7-1-windows-x64-binaries.zip";
    assert_eq!(
        parse_sha256_file(&format!("{hash}  {file}\n"), Some(file)).as_deref(),
        Some(hash)
    );
    assert_eq!(
        parse_sha256_file(&format!("{}  *{file}", hash.to_uppercase()), Some(file)).as_deref(),
        Some(hash)
    );
    assert_eq!(parse_sha256_file(hash, Some(file)).as_deref(), Some(hash));
    // Wrong file, short or non-hex hash, an error page, nothing.
    assert_eq!(
        parse_sha256_file(&format!("{hash}  other.zip"), Some(file)),
        None
    );
    assert_eq!(parse_sha256_file(&hash[..63], None), None);
    assert_eq!(parse_sha256_file(&"z".repeat(64), None), None);
    assert_eq!(
        parse_sha256_file("<!DOCTYPE html><title>403</title>", None),
        None
    );
    assert_eq!(parse_sha256_file("", None), None);
}

#[test]
fn phpmyadmin_version_json_is_read_and_validated() {
    let feed = r#"{
        "version": "5.2.3",
        "date": "2025-10-08",
        "releases": [
            {"version": "5.2.3", "date": "2025-10-08", "php_versions": ">=7.2,<8.4"},
            {"version": "4.9.11", "date": "2023-02-08", "php_versions": ">=5.5,<8.0"}
        ]
    }"#;
    assert_eq!(phpmyadmin_version_from_json(feed).as_deref(), Some("5.2.3"));
    for page in [
        "",
        "<html></html>",
        r#"{"version": "latest"}"#,
        r#"{"version": "../5.2"}"#,
        r#"{"releases": []}"#,
    ] {
        assert_eq!(phpmyadmin_version_from_json(page), None, "{page}");
    }
    let info = phpmyadmin_version("5.2.3");
    assert!(info
        .url
        .ends_with("/phpMyAdmin/5.2.3/phpMyAdmin-5.2.3-all-languages.zip"));
}

#[test]
fn adminer_from_github_carries_the_asset_url_and_digest() {
    let url = "https://github.com/vrana/adminer/releases/download/v6.3.1/adminer-6.3.1.php";
    let info = adminer_release("6.3.1", url, &"d".repeat(64));
    assert_eq!(info.id, "adminer-6.3");
    assert_eq!(info.url, url);
    assert!(url.ends_with(&adminer_asset_name("6.3.1")));
    assert_eq!(info.checksum, Some("d".repeat(64)));

    // Moving from the adminer.org entry to the GitHub one is a change, and the
    // selected flag of the family is kept.
    let mut versions = vec![phpmyadmin_version("5.2.3"), {
        let mut old = adminer_version("6.2.0");
        old.selected = true;
        old
    }];
    assert!(replace_database_tool(
        &mut versions,
        "adminer",
        info.clone()
    ));
    let adminer = versions
        .iter()
        .find(|v| v.id.starts_with("adminer"))
        .unwrap();
    assert_eq!(adminer.checksum, Some("d".repeat(64)));
    assert!(adminer.selected);
    assert!(!replace_database_tool(&mut versions, "adminer", info));
}

#[test]
fn install_refresh_covers_exactly_what_will_be_downloaded() {
    let selection = |engine: &str, tool: &str| PackageSelection {
        php: "php-8.5".into(),
        mysql: "mysql-9.7".into(),
        postgresql: "postgresql-18".into(),
        phpmyadmin: tool.into(),
        database_engine: engine.into(),
    };

    // First-run install of a MySQL + phpMyAdmin stack.
    assert_eq!(
        CatalogParts::for_install(&selection("mysql", "phpmyadmin-5.2"), &[]),
        CatalogParts {
            caddy: true,
            php: true,
            mysql: true,
            phpmyadmin: true,
            ..CatalogParts::default()
        }
    );
    // Legacy settings: Adminer without an engine meant PostgreSQL.
    assert_eq!(
        CatalogParts::for_install(&selection("", "adminer-6.2"), &[]),
        CatalogParts {
            caddy: true,
            php: true,
            postgresql: true,
            adminer: true,
            ..CatalogParts::default()
        }
    );
    // `download_php_version` skips everything but PHP.
    assert_eq!(
        CatalogParts::for_install(
            &selection("mysql", "phpmyadmin-5.2"),
            &["caddy", "mysql", "postgresql", "adminer", "phpmyadmin"],
        ),
        CatalogParts {
            php: true,
            ..CatalogParts::default()
        }
    );
    // Switching the engine/manager: the web stack is skipped.
    assert_eq!(
        CatalogParts::for_install(
            &selection("mysql", "adminer-6.2"),
            &["caddy", "php", "postgresql"]
        ),
        CatalogParts {
            mysql: true,
            adminer: true,
            ..CatalogParts::default()
        }
    );
}

/// Live check of every upstream source for this platform. Reads metadata only
/// (JSON/HTML pages, HEAD requests, `.sha256` files); downloads no runtime and
/// writes nothing. Run with
/// `cargo test --lib -- --ignored live_catalog_refresh_resolves_newest_releases --nocapture`.
#[tokio::test]
#[ignore]
async fn live_catalog_refresh_resolves_newest_releases() {
    let client = catalog_http_client().unwrap();
    let platform = Platform::current();
    let known = embedded_default_runtime_config();
    let (upstream, report) = fetch_upstream(
        &client,
        platform,
        CatalogParts::ALL,
        &known,
        &[PackageSelection::default()],
    )
    .await;
    println!("platform: {}", platform.url_key());
    println!("refreshed: {:?}", report.refreshed);
    println!("failed: {:?}", report.failed);

    let mut config = known.clone();
    apply_upstream(&mut config, upstream);
    let show = |name: &str, versions: &[VersionInfo]| {
        for info in versions {
            println!(
                "{name:<11} {:<14} {:<10} selected={:<5} lts={:<5} sha256={:<5} {}",
                info.id,
                info.version,
                info.selected,
                info.lts,
                info.checksums.for_platform(platform).is_some(),
                platform_url(&info.urls, platform).map_or("-", String::as_str)
            );
        }
    };
    show("Caddy", &config.binaries.caddy.versions);
    show(
        "PHP",
        &config
            .binaries
            .php
            .versions
            .iter()
            .filter(|info| !info.eol)
            .cloned()
            .collect::<Vec<_>>(),
    );
    show("MySQL", &config.binaries.mysql.versions);
    show("PostgreSQL", &config.binaries.postgresql.versions);
    for tool in &config.binaries.phpmyadmin.versions {
        println!(
            "{:<11} {:<14} {:<10} selected={:<5} sha256={:<5} {}",
            "DB tool",
            tool.id,
            tool.version,
            tool.selected,
            tool.checksum.is_some(),
            tool.url
        );
    }
    assert!(report.failed.is_empty(), "{:?}", report.failed);
}
