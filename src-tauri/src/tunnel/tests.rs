use super::*;

#[test]
fn extracts_ngrok_url_from_started_tunnel_line() {
    let line = r#"t=2026-10-28T21:00:00+0700 lvl=info msg="started tunnel" obj=tunnels name=command_line addr=http://127.0.0.1:8080 url=https://demo-random.ngrok-free.app"#;
    assert_eq!(
        extract_ngrok_url(line).as_deref(),
        Some("https://demo-random.ngrok-free.app")
    );
}

#[test]
fn ignores_lines_without_public_url() {
    assert!(extract_ngrok_url("lvl=info msg=\"client session established\"").is_none());
    assert!(extract_ngrok_url("lvl=info addr=http://127.0.0.1:8080").is_none());
}

#[test]
fn reserved_domain_accepts_hosts_and_urls_and_rejects_junk() {
    assert_eq!(
        normalize_ngrok_domain("top-deadly-squirrel.ngrok-free.app").unwrap(),
        "top-deadly-squirrel.ngrok-free.app"
    );
    assert_eq!(
        normalize_ngrok_domain(" https://Top-Deadly-Squirrel.ngrok-free.app/ ").unwrap(),
        "top-deadly-squirrel.ngrok-free.app"
    );
    assert_eq!(normalize_ngrok_domain("  ").unwrap(), "");
    for bad in [
        "not a domain",
        "singlelabel",
        "-bad.ngrok-free.app",
        "bad-.ngrok-free.app",
        "a..b",
        "http://",
        "a b.ngrok-free.app",
    ] {
        assert!(normalize_ngrok_domain(bad).is_err(), "{bad}");
    }
}

#[test]
fn request_lines_cannot_set_the_public_url() {
    let line = r#"lvl=info msg="join connections" obj=join url=https://attacker.example"#;
    assert!(extract_ngrok_url(line).is_none());
}

#[test]
fn stop_cancels_a_start_in_progress() {
    let before = STOP_GENERATION.load(Ordering::SeqCst);
    stop_https_tunnel().expect("stop failed");
    assert!(STOP_GENERATION.load(Ordering::SeqCst) > before);
}

#[test]
fn explains_missing_authtoken() {
    let line = r#"t=2026-10-28T21:00:00+0700 lvl=eror msg="failed to reconnect session" obj=tunnels.session err="authentication failed: Usage of ngrok requires a verified account and authtoken.\n\nERR_NGROK_4018\n""#;
    let error = extract_ngrok_error(line).unwrap();
    assert!(error.contains("authtoken"));
    assert!(error.contains(NGROK_SIGNUP_URL));
}

#[test]
fn ignores_info_lines_as_errors() {
    assert!(extract_ngrok_error("lvl=info msg=\"no configuration paths supplied\"").is_none());
}

#[test]
fn reads_authtoken_from_ngrok_config() {
    assert!(config_has_authtoken(
        "version: \"3\"\nagent:\n    authtoken: abc123\n"
    ));
    assert!(!config_has_authtoken(
        "version: \"3\"\nagent:\n    authtoken: \"\"\n"
    ));
}

#[test]
fn explains_a_static_domain_from_another_account() {
    let line = r#"lvl=eror msg="session closing" obj=tunnels.session err="failed to start tunnel: Only paid plans may create endpoints with custom subdomains.\nFailed to create an endpoint with the custom subdomain 'ngrok-free.app' for the account 'Some One'.\nThis account is on the 'Free' plan.\n\nERR_NGROK_313\n""#;
    let error = extract_ngrok_error(line).unwrap();
    assert!(error.contains("same ngrok account"));
    assert!(error.contains("clear the domain"));
}

#[test]
fn every_supported_platform_has_a_pinned_ngrok_download() {
    use install::{ngrok_download, NGROK_VERSION};
    for (os, arch) in [
        ("windows", "x86_64"),
        ("windows", "aarch64"),
        ("linux", "x86_64"),
        ("linux", "aarch64"),
        ("macos", "x86_64"),
        ("macos", "aarch64"),
    ] {
        let (url, sha256) = ngrok_download(os, arch).unwrap();
        assert!(url.starts_with("https://bin.ngrok.com/"), "{url}");
        assert!(url.contains(&format!("-{NGROK_VERSION}-")), "{url}");
        assert!(url.ends_with(".zip"), "{url}");
        assert_eq!(sha256.len(), 64);
        assert!(sha256.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    assert!(ngrok_download("freebsd", "x86_64").is_err());
}

#[test]
fn an_older_champ_ngrok_is_replaced_but_a_current_one_is_used() {
    use install::{detect_ngrok, ngrok_executable_name, runtime_ngrok_paths, NGROK_VERSION};
    let dir = tempfile::tempdir().unwrap();
    let runtime = dir.path();
    let managed = runtime_ngrok_paths(runtime)[0].clone();
    std::fs::create_dir_all(managed.parent().unwrap()).unwrap();
    std::fs::write(&managed, "").unwrap();
    let marker = crate::runtime::layout::marker_path(runtime, "ngrok");

    // The unverified rolling download of earlier CHAMP versions.
    std::fs::write(&marker, "version=v3-stable\n").unwrap();
    assert_ne!(detect_ngrok(runtime).as_deref(), Some(managed.as_path()));

    std::fs::write(&marker, format!("version={NGROK_VERSION}\n")).unwrap();
    assert_eq!(detect_ngrok(runtime), Some(managed));
    assert!(ngrok_executable_name().starts_with("ngrok"));
}
