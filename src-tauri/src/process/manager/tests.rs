use super::caddyfile::generate_caddyfile;
use super::database::{prepare_init_staging_dir, promote_init_staging_dir};
use super::db_tool::database_tool_marker;
use super::htaccess::discover_htaccess_rules;
use super::logs::{format_exit_status, format_process_exit_error, read_log_tail};
use super::mysql::{
    immediate_exit_message, mysql_server_args, mysql_serves_port, remove_stale_mysql_init_files,
};
use super::php_config::{
    apply_php_database_env, generate_php_fpm_conf, php_env_pairs_block, php_mail_lines,
    rotate_php_error_log,
};
use super::platform::{
    ere_literal, find_process_ids_by_executable, lsof_lists_executable, mysql_socket_path,
};
use super::ports::{find_available_port_excluding, first_fallback_port, tcp_port_accepts};
use super::postgresql::{postgresql_accepts_queries, postgresql_serves_port};
use super::{
    for_each_dependent, port_dependents, stack_start_services, wait_until_ready, ProcessManager,
    ServiceProcess,
};
use crate::process::{ServiceState, ServiceType};
use crate::runtime::locator::RuntimePaths;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Stdio;
use std::process::{Child, Command, ExitStatus};
use std::time::{Duration, Instant};

#[cfg(windows)]
fn nonzero_exit_status() -> ExitStatus {
    Command::new("cmd")
        .args(["/C", "exit 7"])
        .status()
        .expect("failed to create nonzero exit status")
}

#[cfg(not(windows))]
fn nonzero_exit_status() -> ExitStatus {
    Command::new("sh")
        .args(["-c", "exit 7"])
        .status()
        .expect("failed to create nonzero exit status")
}

// R-03: MySQL cleanup must match processes by *full path*, not by executable
// name. A binary named `mysqld[.exe]` living under a CHAMP runtime path that
// has nothing running from it must yield zero PIDs, even if the host has its
// own MySQL/MariaDB of the same name running elsewhere. This guards against
// force-killing a user's own database. The name-only `find_all_mysql_processes`
// helper was removed; MySQL now shares Caddy/PostgreSQL's path-verified finder.
#[test]
fn test_find_process_ids_by_executable_ignores_same_name_other_path() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let exe_name = if cfg!(windows) {
        "mysqld.exe"
    } else {
        "mysqld"
    };
    // A path under a throwaway dir: nothing is ever launched from here, so
    // regardless of any real mysqld running on the machine, the result is empty.
    let fake_mysql = temp.path().join("runtime").join("mysql").join(exe_name);

    let pids = find_process_ids_by_executable(&fake_mysql)
        .expect("finder should succeed even when no matching process exists");

    assert!(
        pids.is_empty(),
        "expected no PIDs for a same-named binary at an unused path, got {:?}",
        pids
    );
}

/// The finder must see a real process by its image path, and fast: the
/// PowerShell/WMI lookup it replaced took about 650 ms a call on Windows.
#[cfg(windows)]
#[test]
fn test_find_process_ids_by_executable_finds_this_process_quickly() {
    let me = std::env::current_exe().expect("current exe");
    let started = Instant::now();
    let pids = find_process_ids_by_executable(&me).expect("finder should succeed");
    let elapsed = started.elapsed();
    assert!(
        pids.contains(&std::process::id()),
        "expected {} in {:?}",
        std::process::id(),
        pids
    );
    assert!(
        elapsed < Duration::from_millis(400),
        "lookup took {elapsed:?}"
    );
    assert!(super::platform::process_exists_uncached(std::process::id()));
    assert!(!super::platform::process_exists_uncached(u32::MAX - 1));
}

#[test]
fn test_format_exit_status_human_readable() {
    let status = nonzero_exit_status();
    let formatted = format_exit_status(status);
    assert!(formatted.contains("7"), "unexpected format: {}", formatted);
    assert!(
        !formatted.contains("ExitStatus("),
        "status should be user-friendly: {}",
        formatted
    );
}

#[test]
fn test_format_process_exit_error_includes_log_tail() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system time before UNIX_EPOCH")
        .as_nanos();
    let log_path = std::env::temp_dir().join(format!("champ-process-error-{}.log", unique));
    std::fs::write(
        &log_path,
        "line 1\nline 2\nline 3\nfatal startup error on line 4\n",
    )
    .expect("failed to write temp log");

    let status = nonzero_exit_status();
    let message = format_process_exit_error(
        "Service exited unexpectedly",
        status,
        Some(log_path.as_path()),
    );

    assert!(message.contains("exit code 7"));
    assert!(message.contains("Log file:"));
    assert!(message.contains("fatal startup error on line 4"));

    let _ = std::fs::remove_file(log_path);
}

/// Independent of the developer's real settings.json.
fn test_manager() -> ProcessManager {
    ProcessManager::with_settings(crate::config::AppSettings::default())
}

#[test]
fn test_process_manager_new() {
    let manager = test_manager();

    assert_eq!(manager.services.len(), 4);

    let caddy = manager.services.get(&ServiceType::Caddy).unwrap();
    assert_eq!(caddy.name, ServiceType::Caddy);
    assert_eq!(caddy.state, ServiceState::Stopped);
    assert_eq!(caddy.port, 8080);
    assert!(caddy.child.is_none());

    let postgresql = manager.services.get(&ServiceType::PostgreSQL).unwrap();
    assert_eq!(postgresql.name, ServiceType::PostgreSQL);
    assert_eq!(postgresql.state, ServiceState::Stopped);
    assert_eq!(postgresql.port, 5432);
}

#[test]
fn test_process_manager_default() {
    let manager = ProcessManager::default();
    assert_eq!(manager.services.len(), 4);
    assert!(manager.runtime_paths.is_none());
}

#[test]
fn test_status_of_service() {
    let manager = test_manager();

    assert_eq!(manager.status(ServiceType::Caddy), ServiceState::Stopped);
    assert_eq!(manager.status(ServiceType::PhpFpm), ServiceState::Stopped);
    assert_eq!(manager.status(ServiceType::MySQL), ServiceState::Stopped);
    assert_eq!(
        manager.status(ServiceType::PostgreSQL),
        ServiceState::Stopped
    );
}

#[test]
fn test_get_all_statuses() {
    let manager = test_manager();
    let statuses = manager.get_all_statuses();

    assert_eq!(statuses.len(), 4);

    let caddy_info = statuses.get(&ServiceType::Caddy).unwrap();
    assert_eq!(caddy_info.service_type, ServiceType::Caddy);
    assert_eq!(caddy_info.state, ServiceState::Stopped);
    assert_eq!(caddy_info.port, 8080);
}

#[test]
fn test_stop_already_stopped_service() {
    let mut manager = test_manager();

    let result = manager.stop(ServiceType::Caddy);
    assert!(result.is_ok());
    assert_eq!(manager.status(ServiceType::Caddy), ServiceState::Stopped);
}

#[test]
fn test_service_error_state_handling() {
    let mut manager = test_manager();

    let service = manager.services.get_mut(&ServiceType::MySQL).unwrap();
    service.state = ServiceState::Error;
    service.error_message = Some("Test error".to_string());

    assert_eq!(manager.status(ServiceType::MySQL), ServiceState::Error);

    let statuses = manager.get_all_statuses();
    let mysql_info = statuses.get(&ServiceType::MySQL).unwrap();
    assert_eq!(mysql_info.state, ServiceState::Error);
    assert_eq!(mysql_info.error_message, Some("Test error".to_string()));
}

#[test]
fn test_update_health_with_no_processes() {
    let mut manager = test_manager();

    manager.update_health();

    assert_eq!(manager.status(ServiceType::Caddy), ServiceState::Stopped);
    assert_eq!(manager.status(ServiceType::PhpFpm), ServiceState::Stopped);
    assert_eq!(manager.status(ServiceType::MySQL), ServiceState::Stopped);
    assert_eq!(
        manager.status(ServiceType::PostgreSQL),
        ServiceState::Stopped
    );
}

#[test]
fn test_port_assignment_for_services() {
    let manager = test_manager();

    let caddy = manager.services.get(&ServiceType::Caddy).unwrap();
    assert_eq!(caddy.port, 8080);

    let php = manager.services.get(&ServiceType::PhpFpm).unwrap();
    assert_eq!(php.port, 9000);

    let mysql = manager.services.get(&ServiceType::MySQL).unwrap();
    assert_eq!(mysql.port, 3306);

    let postgresql = manager.services.get(&ServiceType::PostgreSQL).unwrap();
    assert_eq!(postgresql.port, 5432);
}

#[test]
fn test_find_available_port_skips_busy_preferred_port() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("failed to bind temporary port");
    let preferred_port = listener
        .local_addr()
        .expect("failed to read temporary port")
        .port();

    let selected = find_available_port_excluding(ServiceType::Caddy, preferred_port, &[])
        .expect("expected fallback port");

    assert_ne!(selected, preferred_port);
}

#[test]
fn test_find_available_port_skips_reserved_stack_ports() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("failed to bind temporary port");
    let preferred_port = listener
        .local_addr()
        .expect("failed to read temporary port")
        .port();
    drop(listener);

    let selected =
        find_available_port_excluding(ServiceType::PhpFpm, preferred_port, &[preferred_port])
            .expect("expected fallback port");

    assert_ne!(selected, preferred_port);
}

#[test]
fn test_mysql_default_fallback_does_not_use_first_adjacent_port() {
    assert_eq!(
        first_fallback_port(ServiceType::MySQL, crate::config::DEFAULT_PORTS.mysql),
        crate::config::DEFAULT_PORTS.mysql + 2
    );
}

#[test]
fn test_htaccess_parser_maps_extensionless_php_and_error_document() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let project = temp.path().join("IT-NVC");
    std::fs::create_dir_all(&project).expect("failed to create project dir");
    std::fs::write(
        project.join(".htaccess"),
        r#"
RewriteEngine On
ErrorDocument 404 /404.php
RewriteCond %{REQUEST_FILENAME} !-d
RewriteCond %{REQUEST_FILENAME} !-f
RewriteRule (.*) $1.php [L]
"#,
    )
    .expect("failed to write htaccess");

    let rules = discover_htaccess_rules(temp.path());

    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].request_prefix, "/IT-NVC");
    assert_eq!(rules[0].project_prefix, "/IT-NVC");
    assert!(rules[0].extensionless_php);
    assert_eq!(rules[0].error_404.as_deref(), Some("/IT-NVC/404.php"));
}

#[test]
fn test_htaccess_parser_maps_nested_relative_front_controller() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let public = temp.path().join("demo").join("public");
    std::fs::create_dir_all(&public).expect("failed to create public dir");
    std::fs::write(
        public.join(".htaccess"),
        r#"
RewriteEngine On
RewriteCond %{REQUEST_FILENAME} !-d
RewriteCond %{REQUEST_FILENAME} !-f
RewriteRule ^ index.php [L]
Options -Indexes
"#,
    )
    .expect("failed to write htaccess");

    let rules = discover_htaccess_rules(temp.path());

    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].request_prefix, "/demo/public");
    assert_eq!(
        rules[0].front_controller.as_deref(),
        Some("/demo/public/index.php")
    );
    assert!(rules[0].disable_indexes);
}

#[test]
fn test_htaccess_parser_maps_php_directory_index() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let project = temp.path().join("demo");
    std::fs::create_dir_all(&project).expect("failed to create project dir");
    std::fs::write(
        project.join(".htaccess"),
        "DirectoryIndex home.php index.html index.php\n",
    )
    .expect("failed to write htaccess");

    let rules = discover_htaccess_rules(temp.path());

    assert_eq!(rules.len(), 1);
    assert_eq!(
        rules[0].directory_indexes,
        vec!["home.php".to_string(), "index.php".to_string()]
    );
}

/// Live check: `CHAMP_TEST_CADDY=<path to caddy> cargo test -- --ignored caddy_accepts`.
#[test]
#[ignore]
fn caddy_accepts_the_generated_htaccess_rules() {
    let Some(caddy) = std::env::var_os("CHAMP_TEST_CADDY") else {
        eprintln!("CHAMP_TEST_CADDY is not set; skipping");
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let projects = temp.path().join("projects");
    let config = temp.path().join("config");
    let logs = temp.path().join("logs");
    for dir in [&config, &logs, &temp.path().join("adminer")] {
        std::fs::create_dir_all(dir).unwrap();
    }
    for (folder, htaccess) in [
        (
            "grav",
            "RewriteEngine On\nRewriteRule ^(user)/(.*)\\.(txt|md|yaml|yml|php|twig|sh|bat)$ error [F]\nRewriteCond %{REQUEST_FILENAME} !-f\nRewriteRule ^(.*)$ index.php?url=$1 [QSA,L]\n",
        ),
        (
            "shop",
            "<FilesMatch \"\\.(sql|log|ini)$\">\nRequire all denied\n</FilesMatch>\n<Files \"*.bak\">\nDeny from all\n</Files>\n",
        ),
    ] {
        let dir = projects.join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".htaccess"), htaccess).unwrap();
    }
    let runtime_paths = RuntimePaths {
        caddy: caddy.clone().into(),
        php_cgi: temp.path().join("php-cgi"),
        php_ini: temp.path().join("php.ini"),
        mysql: temp.path().join("mysql"),
        postgresql: temp.path().join("postgres"),
        adminer: temp.path().join("adminer"),
        mysql_data_dir: temp.path().join("mysql-data"),
        postgresql_data_dir: temp.path().join("postgresql-data"),
        logs_dir: logs,
        config_dir: config.clone(),
        projects_dir: projects,
    };
    for file in [
        "grav/user/accounts/admin.yaml",
        "grav/user/pages/photo.png",
        "shop/backup.sql",
        "shop/notes.bak",
        "shop/readme.txt",
    ] {
        let path = runtime_paths.projects_dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "secret").unwrap();
    }
    const PORT: u16 = 18_091;
    let caddyfile = config.join("Caddyfile");
    generate_caddyfile(
        &caddyfile,
        &runtime_paths,
        PORT,
        9000,
        &config.join("welcome"),
        true,
        false,
    )
    .unwrap();

    let output = std::process::Command::new(&caddy)
        .args(["validate", "--adapter", "caddyfile", "--config"])
        .arg(&caddyfile)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "caddy validate failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stderr),
        std::fs::read_to_string(&caddyfile).unwrap()
    );

    let mut server = std::process::Command::new(&caddy)
        .args(["run", "--adapter", "caddyfile", "--config"])
        .arg(&caddyfile)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let status_of = |host: &str, path: &str| -> u16 {
        use std::io::{Read, Write};
        for _ in 0..50 {
            if let Ok(mut stream) = std::net::TcpStream::connect(("127.0.0.1", PORT)) {
                write!(
                    stream,
                    "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
                let mut response = String::new();
                let _ = stream.read_to_string(&mut response);
                return response
                    .split_whitespace()
                    .nth(1)
                    .and_then(|code| code.parse().ok())
                    .unwrap_or(0);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        0
    };
    let results = [
        ("localhost", "/grav/user/accounts/admin.yaml", 403),
        ("localhost", "/grav/user/pages/photo.png", 200),
        ("localhost", "/shop/backup.sql", 403),
        ("localhost", "/shop/BACKUP.SQL", 403),
        ("localhost", "/shop/notes.bak", 403),
        ("localhost", "/shop/readme.txt", 200),
        ("shop.localhost", "/backup.sql", 403),
        ("shop.localhost", "/readme.txt", 200),
        ("grav.localhost", "/user/accounts/admin.yaml", 403),
    ]
    .map(|(host, path, expected)| (host, path, expected, status_of(host, path)));
    let _ = server.kill();
    let _ = server.wait();
    for (host, path, expected, actual) in results {
        assert_eq!(actual, expected, "{host}{path}");
    }
}

#[test]
fn test_generate_caddyfile_includes_htaccess_compatibility_rules() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let projects = temp.path().join("projects");
    let config = temp.path().join("config");
    let logs = temp.path().join("logs");
    let adminer = temp.path().join("adminer");
    let project = projects.join("IT-NVC");
    std::fs::create_dir_all(&project).expect("failed to create project dir");
    std::fs::create_dir_all(&config).expect("failed to create config dir");
    std::fs::create_dir_all(&logs).expect("failed to create logs dir");
    std::fs::create_dir_all(&adminer).expect("failed to create adminer dir");
    std::fs::write(
        project.join(".htaccess"),
        "RewriteEngine On\nRewriteRule (.*) $1.php [L]\nErrorDocument 404 /404.php\n",
    )
    .expect("failed to write htaccess");

    let runtime_paths = RuntimePaths {
        caddy: temp.path().join("caddy"),
        php_cgi: temp.path().join("php-cgi"),
        php_ini: temp.path().join("php.ini"),
        mysql: temp.path().join("mysql"),
        postgresql: temp.path().join("postgres"),
        adminer,
        mysql_data_dir: temp.path().join("mysql-data"),
        postgresql_data_dir: temp.path().join("postgresql-data"),
        logs_dir: logs,
        config_dir: config.clone(),
        projects_dir: projects,
    };
    let caddyfile = config.join("Caddyfile");

    generate_caddyfile(
        &caddyfile,
        &runtime_paths,
        8080,
        9000,
        &config.join("welcome"),
        true,
        false,
    )
    .expect("failed to generate Caddyfile");
    let content = std::fs::read_to_string(caddyfile).expect("failed to read Caddyfile");

    assert!(content.contains("@champWelcome"));
    assert!(content.contains("not file index.html index.htm index.php"));
    assert!(content.contains("@htaccessExtPhp_0_IT_NVC"));
    assert!(content.contains("rewrite * {file_match.relative}"));
    assert!(content.contains("@htaccessError404_0_IT_NVC"));
    assert!(content.contains("rewrite * /IT-NVC/404.php"));
    // The access log is never read by CHAMP; it must not grow without bound.
    assert!(content.contains("roll_size 10MiB"));
    assert!(content.contains("roll_keep 2"));
    // Caddy must not write autosave.json into the user's profile.
    assert!(content.contains("persist_config off"));
}

/// Everything `generate_caddyfile` needs under one temp folder.
fn caddy_fixture(temp: &Path) -> RuntimePaths {
    let paths = RuntimePaths {
        caddy: temp.join("caddy"),
        php_cgi: temp.join("php-cgi"),
        php_ini: temp.join("php.ini"),
        mysql: temp.join("mysqld"),
        postgresql: temp.join("postgres"),
        adminer: temp.join("adminer"),
        mysql_data_dir: temp.join("mysql").join("data"),
        postgresql_data_dir: temp.join("postgresql").join("data"),
        logs_dir: temp.join("logs"),
        config_dir: temp.join("config"),
        projects_dir: temp.join("projects"),
    };
    for dir in [
        &paths.adminer,
        &paths.logs_dir,
        &paths.config_dir,
        &paths.projects_dir,
    ] {
        std::fs::create_dir_all(dir).expect("failed to create fixture dir");
    }
    paths
}

fn generated_caddyfile(paths: &RuntimePaths) -> String {
    let caddyfile = paths.config_dir.join("Caddyfile");
    generate_caddyfile(
        &caddyfile,
        paths,
        8080,
        9000,
        &paths.config_dir.join("welcome"),
        true,
        false,
    )
    .expect("failed to generate Caddyfile");
    std::fs::read_to_string(caddyfile).expect("failed to read Caddyfile")
}

#[test]
fn caddyfile_binds_loopback_and_gates_database_tools_first() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let content = generated_caddyfile(&caddy_fixture(temp.path()));

    assert!(content.contains("bind 127.0.0.1"));
    assert!(content.contains("not host localhost 127.0.0.1 *.localhost"));
    assert!(content.contains("header X-Forwarded-For *"));

    let first_handle = content.find("handle ").expect("no handle block");
    assert_eq!(
        first_handle,
        content.find("handle @dbToolsNotLocal").unwrap(),
        "the database tool gate must be the first handle"
    );
    assert!(
        content.find("handle @dbToolsForwarded").unwrap()
            < content.find("handle_path /adminer/*").unwrap()
    );
}

#[test]
fn caddyfile_hides_dotfiles_except_well_known() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let content = generated_caddyfile(&caddy_fixture(temp.path()));

    assert!(content.contains("path */.*"));
    assert!(content.contains("not path */.well-known/*"));
    assert!(
        content.find("handle @dotfiles").unwrap() < content.find("handle @phpFile").unwrap(),
        "dotfiles must be refused before any PHP handler can run them"
    );
}

/// The `*.localhost` site, checked end to end against real Caddy and PHP when
/// it was written (see `welcome::tests::caddy_check_writes_full_config`).
#[test]
fn project_domains_site_maps_names_to_folders_safely() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let paths = caddy_fixture(temp.path());
    let private = paths.projects_dir.join("blog").join("private");
    std::fs::create_dir_all(&private).unwrap();
    std::fs::write(private.join(".htaccess"), "Deny from all\n").unwrap();
    let content = generated_caddyfile(&paths);

    let site = &content[content
        .find("http://*.localhost:8080 {")
        .expect("no domain site")..];
    assert!(site.contains("bind 127.0.0.1"));
    assert!(site.contains(super::caddyfile::PROJECT_HOST_REGEXP));
    assert!(site.contains("{re.project.1}/public"));
    assert!(site.contains("try_files {path}/index.php {path}/index.html"));
    // Refusals come before the project handler, as in the main site.
    let project = site.find("handle @project").unwrap();
    assert!(site.find("handle @dotfiles").unwrap() < project);
    let deny = site
        .find("host blog.localhost")
        .expect("deny rule for the domain");
    assert!(deny < project);
    assert!(site[deny..].starts_with("host blog.localhost\n        path /private /private/*"));

    // Only plain DNS labels reach a folder: nothing that could climb out.
    let host = regex_lite_match(super::caddyfile::PROJECT_HOST_REGEXP);
    assert!(host("shop.localhost") && host("My-App2.localhost"));
    for bad in [
        "localhost",
        ".localhost",
        "a.b.localhost",
        "a_b.localhost",
        "..localhost",
        "-a.localhost",
        "a\\b.localhost",
    ] {
        assert!(!host(bad), "{bad}");
    }
}

/// The v2.1.0 redirect loop: a project served from its folder root whose
/// `index.php` sends `Location: view/index`. `/view/index` must reach
/// `view/index.php`, and an unknown path must not fall back to the root
/// `index.php` (which would redirect to `view/view/index`, and so on).
#[test]
fn domain_site_maps_extensionless_php_and_has_no_blind_fallback_at_the_folder_root() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let paths = caddy_fixture(temp.path());
    let site_content = generated_caddyfile(&paths);
    let site = &site_content[site_content.find("http://*.localhost:8080 {").unwrap()..];

    let public = &site[site.find("handle @publicRoot {").unwrap()..];
    let public = &public[..public.find("file_server").unwrap()];
    assert!(public.contains("{path} {path}.php index.php\n"), "{public}");

    let root = &site[site.find("        handle {\n").unwrap()..];
    let root = &root[..root.find("file_server").unwrap()];
    assert!(root.contains("{path} {path}.php\n"), "{root}");
    assert!(!root.contains(" index.php\n"), "no blind fallback: {root}");
}

#[test]
fn domain_site_keeps_htaccess_front_controllers_per_project() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let paths = caddy_fixture(temp.path());
    let blog = paths.projects_dir.join("blog");
    std::fs::create_dir_all(&blog).unwrap();
    std::fs::write(blog.join("index.php"), "<?php").unwrap();
    std::fs::write(
        blog.join(".htaccess"),
        "RewriteEngine On\nRewriteCond %{REQUEST_FILENAME} !-f\nRewriteCond %{REQUEST_FILENAME} !-d\nRewriteRule . index.php [L]\n",
    )
    .unwrap();
    let content = generated_caddyfile(&paths);
    let site = &content[content.find("http://*.localhost:8080 {").unwrap()..];

    let front = site
        .find("host blog.localhost\n        not path */ *.php")
        .expect("front controller for blog's domain");
    assert!(front < site.find("handle @project").unwrap());
    let rule = &site[front..];
    assert!(rule.contains("rewrite * /index.php"), "{rule}");
    assert!(rule.contains("/projects/blog\""), "{rule}");
}

#[test]
fn project_domains_can_be_turned_off() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let paths = caddy_fixture(temp.path());
    let caddyfile = paths.config_dir.join("Caddyfile");
    generate_caddyfile(
        &caddyfile,
        &paths,
        8080,
        9000,
        &paths.config_dir.join("welcome"),
        false,
        false,
    )
    .unwrap();
    let content = std::fs::read_to_string(caddyfile).unwrap();
    assert!(!content.contains("*.localhost:8080"));
    assert!(content.contains(":8080 {"), "the path site stays");
}

#[test]
fn domain_port80_adds_a_second_listener_to_the_same_site() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let paths = caddy_fixture(temp.path());
    let caddyfile = paths.config_dir.join("Caddyfile");
    generate_caddyfile(
        &caddyfile,
        &paths,
        8080,
        9000,
        &paths.config_dir.join("welcome"),
        true,
        true,
    )
    .unwrap();
    let content = std::fs::read_to_string(caddyfile).unwrap();
    assert!(content.contains("http://*.localhost:80, http://*.localhost:8080 {"));
    // Both listeners stay loopback-only, and the path site keeps its own port.
    assert!(content.contains("bind 127.0.0.1"));
    assert!(content.contains(":8080 {"));
    assert!(!content.contains(":80, :80"));
}

/// Mirrors `PROJECT_HOST_REGEXP` (Go regexp syntax) without a regex crate.
fn regex_lite_match(pattern: &str) -> impl Fn(&str) -> bool {
    assert_eq!(
        pattern, "(?i)^([a-z0-9]([a-z0-9-]*[a-z0-9])?)[.]localhost$",
        "update this mirror together with the pattern"
    );
    |host: &str| {
        let Some(label) = host
            .len()
            .checked_sub(".localhost".len())
            .filter(|&end| host[end..].eq_ignore_ascii_case(".localhost"))
            .map(|end| &host[..end])
        else {
            return false;
        };
        !label.is_empty()
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    }
}

#[test]
fn htaccess_deny_refuses_php_before_php_handlers() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let paths = caddy_fixture(temp.path());
    let uploads = paths.projects_dir.join("shop").join("uploads");
    std::fs::create_dir_all(&uploads).unwrap();
    std::fs::write(uploads.join(".htaccess"), "Deny from all\n").unwrap();

    let content = generated_caddyfile(&paths);

    let deny = content
        .find("handle @htaccessDeny_0_shop_uploads")
        .expect("deny rule must be a handle block");
    assert!(deny < content.find("handle @phpExtensionless").unwrap());
    assert!(deny < content.find("handle @phpFile").unwrap());
    assert!(!content.contains("respond @htaccessDeny"));
}

#[test]
fn htaccess_root_deny_keeps_database_tools_reachable() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let paths = caddy_fixture(temp.path());
    std::fs::write(paths.projects_dir.join(".htaccess"), "Deny from all\n").unwrap();

    let content = generated_caddyfile(&paths);

    assert!(content.contains("not path /adminer /adminer/* /phpmyadmin /phpmyadmin/*"));
}

#[test]
fn htaccess_deny_inside_files_section_does_not_close_the_directory() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let paths = caddy_fixture(temp.path());
    let site = paths.projects_dir.join("site");
    std::fs::create_dir_all(&site).unwrap();
    std::fs::write(
        site.join(".htaccess"),
        "<Files \"config.php\">\nDeny from all\n</Files>\nOptions -Indexes\n",
    )
    .unwrap();

    let rules = discover_htaccess_rules(&paths.projects_dir);

    assert_eq!(rules.len(), 1);
    assert!(!rules[0].deny_all);
    assert!(rules[0].disable_indexes);
}

#[test]
fn htaccess_deny_applies_inside_ifmodule_but_not_with_allow_exception() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let paths = caddy_fixture(temp.path());
    let closed = paths.projects_dir.join("closed");
    let local_only = paths.projects_dir.join("local");
    std::fs::create_dir_all(&closed).unwrap();
    std::fs::create_dir_all(&local_only).unwrap();
    std::fs::write(
        closed.join(".htaccess"),
        "<IfModule mod_authz_core.c>\nRequire all denied\n</IfModule>\n",
    )
    .unwrap();
    std::fs::write(
        local_only.join(".htaccess"),
        "Order Deny,Allow\nDeny from all\nAllow from 127.0.0.1\nOptions -Indexes\n",
    )
    .unwrap();

    let rules = discover_htaccess_rules(&paths.projects_dir);

    let rule = |prefix: &str| {
        rules
            .iter()
            .find(|rule| rule.request_prefix.starts_with(prefix))
            .expect("rule not found")
    };
    assert!(rule("/closed").deny_all);
    assert!(!rule("/local").deny_all);
}

#[test]
fn php_keeps_serving_past_the_default_request_limit() {
    let mut command = Command::new("php-cgi");
    apply_php_database_env(&mut command, 8080, 3306, 5432);
    let value = command
        .get_envs()
        .find(|(key, _)| *key == "PHP_FCGI_MAX_REQUESTS")
        .and_then(|(_, value)| value);
    assert_eq!(value, Some(std::ffi::OsStr::new("0")));
}

fn arg_strings(args: &[std::ffi::OsString]) -> Vec<String> {
    args.iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn mysql_args_ignore_global_config_and_lock_down_file_access() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let paths = caddy_fixture(temp.path());

    let args = arg_strings(&mysql_server_args(&paths, 3306, None));

    assert_eq!(args[0], "--no-defaults", "mysqld requires it to be first");
    assert!(args.contains(&"--bind-address=127.0.0.1".to_string()));
    assert!(args.contains(&"--mysqlx=OFF".to_string()));
    // Binary logs are for replication, which CHAMP never sets up; they cost
    // about 30% on every commit and grew one file per start.
    assert!(args.contains(&"--disable-log-bin".to_string()));
    let secure_dir = temp.path().join("mysql").join("secure-files");
    assert!(args.contains(&format!("--secure-file-priv={}", secure_dir.display())));
    assert!(!args.contains(&"--init-file".to_string()));
}

#[test]
fn mariadb_does_not_get_the_mysql_only_x_plugin_option() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let mut paths = caddy_fixture(temp.path());
    paths.mysql = temp.path().join("mariadbd");

    let args = arg_strings(&mysql_server_args(&paths, 3306, None));

    assert!(!args.contains(&"--mysqlx=OFF".to_string()));
    assert!(!args.contains(&"--disable-log-bin".to_string()));
}

#[test]
fn mysql_socket_stays_inside_the_data_dir_and_within_the_length_limit() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let mut paths = caddy_fixture(temp.path());
    paths.mysql_data_dir = PathBuf::from("/short/data");
    if cfg!(target_os = "windows") {
        assert!(mysql_socket_path(&paths).is_none());
    } else {
        assert_eq!(
            mysql_socket_path(&paths),
            Some(PathBuf::from("/short/data/mysql.sock"))
        );
        paths.mysql_data_dir = PathBuf::from(format!("/{}", "x".repeat(120)));
        assert!(mysql_socket_path(&paths).is_none());
    }
}

#[test]
fn stale_mysql_init_files_are_removed_and_others_kept() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    for name in [
        "mysql_init_user.sql",
        "mysql_init_user_123.sql",
        "mysql.log",
        "mysql_init.log",
    ] {
        std::fs::write(temp.path().join(name), "x").unwrap();
    }

    remove_stale_mysql_init_files(temp.path());

    assert!(!temp.path().join("mysql_init_user.sql").exists());
    assert!(!temp.path().join("mysql_init_user_123.sql").exists());
    assert!(temp.path().join("mysql.log").exists());
    assert!(temp.path().join("mysql_init.log").exists());
}

#[test]
fn init_staging_moves_into_an_empty_target() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let target = temp.path().join("mysql").join("data");
    std::fs::create_dir_all(&target).unwrap();

    let staging = prepare_init_staging_dir(&target, "MySQL").unwrap();
    assert_eq!(staging, temp.path().join("mysql").join("data.initializing"));
    std::fs::create_dir_all(staging.join("mysql")).unwrap();
    promote_init_staging_dir(&staging, &target).unwrap();

    assert!(target.join("mysql").is_dir());
    assert!(!staging.exists());
}

#[test]
fn init_staging_clears_an_interrupted_attempt() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let target = temp.path().join("data");
    let leftover = temp.path().join("data.initializing");
    std::fs::create_dir_all(leftover.join("partial")).unwrap();

    let staging = prepare_init_staging_dir(&target, "MySQL").unwrap();

    assert_eq!(staging, leftover);
    assert!(!leftover.exists());
}

#[test]
fn init_staging_never_touches_a_target_with_files() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let target = temp.path().join("data");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join("ibdata1"), "precious").unwrap();

    let error = prepare_init_staging_dir(&target, "MySQL").unwrap_err();

    assert!(error.contains("not a complete database"));
    assert_eq!(
        std::fs::read_to_string(target.join("ibdata1")).unwrap(),
        "precious"
    );
}

#[test]
fn fallback_port_does_not_replace_the_configured_port() {
    let mut manager = test_manager();

    manager.set_runtime_port(ServiceType::MySQL, 3308);

    assert_eq!(manager.services[&ServiceType::MySQL].port, 3308);
    assert_eq!(manager.settings.mysql_port, 3306);
    assert_eq!(
        ProcessManager::port_for_service(ServiceType::MySQL, &manager.settings),
        3306,
        "the next start must try the configured port again"
    );
}

#[test]
fn update_ports_leaves_a_running_service_on_its_real_port() {
    let mut manager = test_manager();
    manager.set_runtime_port(ServiceType::MySQL, 3308);
    manager.services.get_mut(&ServiceType::MySQL).unwrap().state = ServiceState::Running;

    let settings = crate::config::AppSettings {
        mysql_port: 3310,
        php_port: 9100,
        ..Default::default()
    };
    manager.update_ports(&settings);

    assert_eq!(manager.services[&ServiceType::MySQL].port, 3308);
    assert_eq!(manager.services[&ServiceType::PhpFpm].port, 9100);
    assert_eq!(manager.settings.mysql_port, 3310);
}

#[test]
fn saved_package_selection_reaches_the_next_stack_start() {
    let mut manager = test_manager();
    let mut selection = manager.settings.package_selection.clone();
    selection.database_engine = "postgresql".to_string();

    manager.set_package_selection(selection);

    assert_eq!(
        stack_start_services(&manager.settings.package_selection)[1],
        ServiceType::PostgreSQL
    );
}

#[test]
fn port_changes_reach_the_services_configured_with_that_port() {
    assert_eq!(
        port_dependents(ServiceType::MySQL),
        &[ServiceType::PhpFpm, ServiceType::Caddy]
    );
    assert_eq!(
        port_dependents(ServiceType::PostgreSQL),
        &[ServiceType::PhpFpm, ServiceType::Caddy]
    );
    assert_eq!(port_dependents(ServiceType::PhpFpm), &[ServiceType::Caddy]);
    assert_eq!(port_dependents(ServiceType::Caddy), &[ServiceType::PhpFpm]);
}

/// A short-lived process that exits with a failure code.
fn failing_child() -> Child {
    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new("cmd");
        command.args(["/C", "exit 3"]);
        command
    };
    #[cfg(unix)]
    let mut command = {
        let mut command = Command::new("sh");
        command.args(["-c", "exit 3"]);
        command
    };
    command.spawn().expect("failed to spawn test process")
}

fn service_with_child(child: Child, port: u16) -> ServiceProcess {
    ServiceProcess {
        name: ServiceType::Caddy,
        child: Some(child),
        state: ServiceState::Starting,
        port,
        log_file: None,
        error_message: None,
        external_pid: None,
    }
}

#[test]
fn start_reports_a_process_that_dies_while_loading() {
    // Nothing listens here, so only the exit can end the wait early.
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let free_port = listener.local_addr().unwrap().port();
    drop(listener);
    let mut service = service_with_child(failing_child(), free_port);

    let error =
        wait_until_ready(&mut service, Duration::from_secs(20), tcp_port_accepts).unwrap_err();

    assert!(error.contains("exited during start"), "{error}");
    assert!(error.contains("exit code 3"), "{error}");
    assert!(service.child.is_none());
}

#[test]
fn start_returns_as_soon_as_the_port_accepts() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    // Long enough to outlive the readiness check.
    #[cfg(windows)]
    let child = Command::new("ping")
        .args(["-n", "30", "127.0.0.1"])
        .stdout(Stdio::null())
        .spawn()
        .expect("failed to spawn test process");
    #[cfg(unix)]
    let child = Command::new("sleep")
        .arg("30")
        .spawn()
        .expect("failed to spawn test process");
    let mut service = service_with_child(child, port);

    let started = Instant::now();
    let result = wait_until_ready(&mut service, Duration::from_secs(20), tcp_port_accepts);
    let elapsed = started.elapsed();

    let mut child = service.child.take().expect("child must be kept");
    let _ = child.kill();
    let _ = child.wait();
    assert!(result.is_ok());
    assert!(elapsed < Duration::from_secs(10), "took {elapsed:?}");
}

#[test]
fn readiness_wait_gives_up_without_failing_a_slow_service() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let free_port = listener.local_addr().unwrap().port();
    drop(listener);
    #[cfg(windows)]
    let child = Command::new("ping")
        .args(["-n", "30", "127.0.0.1"])
        .stdout(Stdio::null())
        .spawn()
        .expect("failed to spawn test process");
    #[cfg(unix)]
    let child = Command::new("sleep")
        .arg("30")
        .spawn()
        .expect("failed to spawn test process");
    let mut service = service_with_child(child, free_port);

    let result = wait_until_ready(&mut service, Duration::from_millis(200), tcp_port_accepts);

    let mut child = service
        .child
        .take()
        .expect("slow service must stay attached");
    let _ = child.kill();
    let _ = child.wait();
    assert!(result.is_ok());
}

#[test]
fn log_tail_survives_bytes_that_are_not_utf8() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let log = temp.path().join("mysql.log");
    std::fs::write(&log, b"first\npath \xE0\xB8 broken\nlast\n").unwrap();

    let tail = read_log_tail(&log, 2).expect("tail must not be lost");

    assert!(tail.contains("broken"));
    assert!(tail.ends_with("last"));
    assert!(!tail.contains("first"));
}

#[test]
fn lsof_field_output_matches_the_exact_executable() {
    let output = "p123\nftxt\nn/opt/champ/bin/mysqld\nftxt\nn/usr/lib/dyld\n";
    assert!(lsof_lists_executable(output, "/opt/champ/bin/mysqld"));
    assert!(!lsof_lists_executable(output, "/usr/local/bin/mysqld"));
    assert!(!lsof_lists_executable(
        "p123\nfcwd\n",
        "/opt/champ/bin/mysqld"
    ));
}

#[test]
fn php_error_log_rotates_only_past_its_limit() {
    let temp = tempfile::tempdir().expect("failed to create temp dir");
    let log = temp.path().join("php-errors.log");
    std::fs::write(&log, "12345").unwrap();

    rotate_php_error_log(&log, 10);
    assert!(log.exists());

    rotate_php_error_log(&log, 4);
    assert!(!log.exists());
    assert_eq!(
        std::fs::read_to_string(temp.path().join("php-errors.log.1")).unwrap(),
        "12345"
    );
}

#[test]
fn test_multiple_services_have_independent_states() {
    let mut manager = test_manager();

    let caddy = manager.services.get_mut(&ServiceType::Caddy).unwrap();
    caddy.state = ServiceState::Running;

    let php = manager.services.get_mut(&ServiceType::PhpFpm).unwrap();
    php.state = ServiceState::Starting;

    let mysql = manager.services.get_mut(&ServiceType::MySQL).unwrap();
    mysql.state = ServiceState::Stopped;

    assert_eq!(manager.status(ServiceType::Caddy), ServiceState::Running);
    assert_eq!(manager.status(ServiceType::PhpFpm), ServiceState::Starting);
    assert_eq!(manager.status(ServiceType::MySQL), ServiceState::Stopped);
}

#[test]
fn test_all_services_are_keyed_by_their_own_type() {
    let manager = test_manager();

    for (service_type, process) in &manager.services {
        assert_eq!(process.name, *service_type);
    }
}

#[test]
fn php_mail_lines_route_mail_to_mailpit_only_when_enabled() {
    assert!(php_mail_lines(None).is_empty());

    let windows = crate::addons::PhpMailRoute {
        smtp_port: 1026,
        sendmail_path: None,
    };
    let lines = php_mail_lines(Some(&windows));
    assert!(lines.contains("SMTP = 127.0.0.1\n"));
    assert!(lines.contains("smtp_port = 1026\n"));
    assert!(!lines.contains("sendmail_path"));

    let unix = crate::addons::PhpMailRoute {
        smtp_port: 1025,
        sendmail_path: Some("'/opt/champ/mailpit' sendmail -t -i -S 127.0.0.1:1025".into()),
    };
    assert!(php_mail_lines(Some(&unix))
        .contains("sendmail_path = \"'/opt/champ/mailpit' sendmail -t -i -S 127.0.0.1:1025\"\n"));
}

#[test]
fn php_env_block_escapes_values_for_php_strings() {
    assert!(php_env_pairs_block(&[]).is_empty());
    let block = php_env_pairs_block(&[("CHAMP_X".to_string(), r"a'b\c".to_string())]);
    assert_eq!(
        block,
        concat!(
            r"putenv('CHAMP_X=a\'b\\c');",
            "\n",
            r"$_SERVER['CHAMP_X'] = 'a\'b\\c';",
            "\n"
        )
    );
}

/// Windows does not refuse a connection to a closed localhost port at once:
/// it retries for about 2 s, so a probe used to sit out its whole 300 ms
/// timeout. Readiness and "is CHAMP's database already there?" checks run
/// this on closed ports on every start.
#[test]
fn test_tcp_port_accepts_answers_quickly_for_closed_and_open_ports() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let open_port = listener.local_addr().unwrap().port();
    let closed_port = {
        let probe = TcpListener::bind("127.0.0.1:0").expect("bind");
        probe.local_addr().unwrap().port()
    };

    assert!(tcp_port_accepts(open_port));

    let started = Instant::now();
    assert!(!tcp_port_accepts(closed_port));
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_millis(150),
        "closed-port probe took {elapsed:?}"
    );
}

#[test]
fn a_dependent_that_moves_restarts_what_depends_on_it_once() {
    use ServiceType::{Caddy, MySQL, PhpFpm, PostgreSQL};
    let order = |dependents: &[ServiceType], moves: &[ServiceType]| {
        let mut restarted = Vec::new();
        for_each_dependent(dependents, |service| {
            restarted.push(service);
            moves.contains(&service)
        });
        restarted
    };
    assert_eq!(order(&[PhpFpm], &[]), [PhpFpm]);
    // Caddy moved, PHP restarts and moves too: Caddy still holds PHP's old
    // port, and every PHP page would answer 502.
    assert_eq!(order(port_dependents(Caddy), &[PhpFpm]), [PhpFpm, Caddy]);
    // Caddy's own turn comes anyway.
    assert_eq!(order(port_dependents(MySQL), &[PhpFpm]), [PhpFpm, Caddy]);
    // It ends even when everything moves every time.
    assert!(order(port_dependents(PostgreSQL), &[PhpFpm, Caddy]).len() <= 4);
}

#[test]
fn a_database_left_on_another_port_is_not_adopted() {
    let temp = tempfile::tempdir().unwrap();
    let paths = caddy_fixture(temp.path());
    std::fs::create_dir_all(&paths.mysql_data_dir).unwrap();
    std::fs::create_dir_all(&paths.postgresql_data_dir).unwrap();
    // No record: decided by the pid and the port probe alone, as before.
    assert!(postgresql_serves_port(&paths, 5432));
    assert!(mysql_serves_port(&paths, 3306));

    std::fs::write(
        paths.postgresql_data_dir.join("postmaster.pid"),
        "4242\nC:/data\n1700000000\n5433\n\n127.0.0.1\n",
    )
    .unwrap();
    std::fs::write(paths.mysql_data_dir.join(".champ-port"), "3308").unwrap();
    assert!(postgresql_serves_port(&paths, 5433) && !postgresql_serves_port(&paths, 5432));
    assert!(mysql_serves_port(&paths, 3308) && !mysql_serves_port(&paths, 3306));
}

#[test]
fn an_updated_database_tool_changes_the_marker() {
    let temp = tempfile::tempdir().unwrap();
    let paths = caddy_fixture(temp.path());
    let runtime = paths.config_dir.parent().unwrap().join("runtime");
    std::fs::create_dir_all(&runtime).unwrap();
    assert_eq!(database_tool_marker(&paths, "adminer-5.4"), "adminer-5.4");
    let marker = runtime.join("adminer_installed.txt");
    std::fs::write(&marker, "version=5.4.1\n").unwrap();
    let before = database_tool_marker(&paths, "adminer-5.4");
    std::fs::write(&marker, "version=5.4.2\n").unwrap();
    assert_ne!(before, database_tool_marker(&paths, "adminer-5.4"));
}

#[test]
fn php_fpm_conf_leaves_the_users_limits_alone() {
    let temp = tempfile::tempdir().unwrap();
    let paths = caddy_fixture(temp.path());
    let conf = temp.path().join("php-fpm.conf");
    generate_php_fpm_conf(&conf, &paths, 9000).unwrap();
    let directives: Vec<String> = std::fs::read_to_string(&conf)
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with(';'))
        .map(str::to_string)
        .collect();
    for key in ["memory_limit", "request_terminate_timeout"] {
        assert!(!directives.iter().any(|line| line.contains(key)), "{key}");
    }
    assert!(directives
        .iter()
        .any(|line| line == "listen = 127.0.0.1:9000"));
}

#[test]
fn a_path_becomes_a_literal_pattern() {
    let path = "/opt/tools (x64)/c++.d/caddy";
    let pattern = ere_literal(path);
    assert_eq!(pattern, r"/opt/tools \(x64\)/c\+\+\.d/caddy");
    assert!(regex::Regex::new(&pattern).unwrap().is_match(path));
}

#[test]
fn a_failed_mysql_start_never_advises_deleting_the_databases() {
    let message = immediate_exit_message(
        nonzero_exit_status(),
        Path::new("mysql.log"),
        3306,
        Path::new("/champ/mysql/data"),
    );
    assert!(message.contains("/champ/mysql/data") && message.contains("port 3306"));
    assert!(message.contains("\n4. ") && message.contains("\n   - Rename that data directory"));
    assert!(!message.contains("- Delete"), "{message}");
}

#[test]
fn postgresql_is_ready_only_when_its_state_says_so() {
    let temp = tempfile::tempdir().unwrap();
    assert!(
        postgresql_accepts_queries(temp.path()),
        "no file: the port decides"
    );
    for (state, ready) in [("starting", false), ("stopping", false), ("ready   ", true)] {
        std::fs::write(
            temp.path().join("postmaster.pid"),
            format!("1\nC:/data\n1700000000\n5432\n\n127.0.0.1\n0\n{state}\n"),
        )
        .unwrap();
        assert_eq!(postgresql_accepts_queries(temp.path()), ready, "{state}");
    }
}
