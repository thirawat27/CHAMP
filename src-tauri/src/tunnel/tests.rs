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

/// The markup of ngrok's archive page, trimmed to three downloads: a link,
/// then its archive type, architecture, and SHA-256 field.
const NGROK_PAGE: &str = r#"<div class="link"> <div> <a href="https://bin.ngrok.com/a/aRziRv7A9Eu/ngrok-v3-3.39.13-windows-amd64.tar.gz" class="btn download"> <img src="/download.png" alt=download> </a> </div> <div class="archive">.tar.gz</div> <div class="sha"> <input type="text" readonly value="1111111111111111111111111111111111111111111111111111111111111111"> </div> </div>
<div class="link"> <div> <a href="https://bin.ngrok.com/a/VUnfuMhAnU/ngrok-v3-3.39.13-windows-amd64.zip" class="btn download"> <img src="/download.png" alt=download> </a> </div> <div class="archive">.zip</div> <div class="arch">64-bit</div> <div class="sha"> <input type="text" readonly value="438BAD3DBEFD7E244BE9DFAE3889DCF99073B515845B66AB5617E4887BC24636"> </div> </div>
<div class="link"> <div> <a href="https://bin.ngrok.com/a/msmi2kd3cjc/ngrok-v3-3.39.13-darwin-arm64.zip" class="btn download"> </a> </div> <div class="sha"> <input type="text" readonly value="514967480546b968e87e9ec47efd513ce5012e11000957f9696a05c73b05b908"> </div> </div>"#;

#[test]
fn the_newest_ngrok_and_its_checksum_come_from_the_release_page() {
    use install::parse_ngrok_archive;
    let windows = parse_ngrok_archive(NGROK_PAGE, "windows-amd64").unwrap();
    assert_eq!(windows.version, "3.39.13");
    assert_eq!(
        windows.url,
        "https://bin.ngrok.com/a/VUnfuMhAnU/ngrok-v3-3.39.13-windows-amd64.zip"
    );
    // The .zip's own checksum, not the .tar.gz one before it, lowercased.
    assert_eq!(
        windows.sha256,
        "438bad3dbefd7e244be9dfae3889dcf99073b515845b66ab5617e4887bc24636"
    );
    let mac = parse_ngrok_archive(NGROK_PAGE, "darwin-arm64").unwrap();
    assert!(mac.sha256.starts_with("514967"));
    // Not on the page: no download, never a guess.
    assert!(parse_ngrok_archive(NGROK_PAGE, "linux-arm64").is_none());
}

#[test]
fn a_download_without_its_checksum_is_never_offered() {
    use install::parse_ngrok_archive;
    let page = r#"<a href="https://bin.ngrok.com/a/x/ngrok-v3-3.40.0-linux-amd64.zip" class="btn"></a><a href="https://bin.ngrok.com/a/y/ngrok-v3-3.40.0-linux-arm64.zip"></a><input value="2222222222222222222222222222222222222222222222222222222222222222">"#;
    // The checksum after the arm64 link must not be taken for amd64.
    assert!(parse_ngrok_archive(page, "linux-amd64").is_none());
    assert!(parse_ngrok_archive(page, "linux-arm64").is_some());
    let odd_version = r#"<a href="https://bin.ngrok.com/a/z/ngrok-v3-latest-linux-amd64.zip"></a><input value="3333333333333333333333333333333333333333333333333333333333333333">"#;
    assert!(parse_ngrok_archive(odd_version, "linux-amd64").is_none());
    assert!(parse_ngrok_archive("", "linux-amd64").is_none());
}

#[test]
fn every_supported_platform_has_an_ngrok_name() {
    use install::ngrok_platform;
    for (os, arch, name) in [
        ("windows", "x86_64", "windows-amd64"),
        ("windows", "aarch64", "windows-arm64"),
        ("linux", "x86_64", "linux-amd64"),
        ("linux", "aarch64", "linux-arm64"),
        ("macos", "x86_64", "darwin-amd64"),
        ("macos", "aarch64", "darwin-arm64"),
    ] {
        assert_eq!(ngrok_platform(os, arch).unwrap(), name);
    }
    assert!(ngrok_platform("freebsd", "x86_64").is_err());
}

#[test]
fn an_unverified_champ_ngrok_is_replaced_but_a_verified_one_is_used() {
    use install::{detect_ngrok, ngrok_executable_name, runtime_ngrok_paths};
    let dir = tempfile::tempdir().unwrap();
    let runtime = dir.path();
    let managed = runtime_ngrok_paths(runtime)[0].clone();
    std::fs::create_dir_all(managed.parent().unwrap()).unwrap();
    std::fs::write(&managed, "").unwrap();
    let marker = crate::runtime::layout::marker_path(runtime, "ngrok");

    // The unverified rolling download of earlier CHAMP versions.
    std::fs::write(&marker, "version=v3-stable\n").unwrap();
    assert_ne!(detect_ngrok(runtime).as_deref(), Some(managed.as_path()));

    // Any verified install counts; it is not re-downloaded on every start.
    std::fs::write(&marker, "version=3.39.13\n").unwrap();
    assert_eq!(detect_ngrok(runtime), Some(managed));
    assert!(ngrok_executable_name().starts_with("ngrok"));
}
