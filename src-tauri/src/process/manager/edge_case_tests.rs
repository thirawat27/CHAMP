//! Adversarial edge cases for the `.htaccess` → Caddyfile translation and the
//! project-domain helpers. The "real bugs" section pins defects that were
//! fixed; the live Caddy checks run only with `CHAMP_TEST_CADDY` set.

use super::caddyfile::generate_caddyfile;
use super::htaccess::{
    caddy_matcher_name, caddy_regexp_usable, caddy_token, deny_path_regexp,
    discover_htaccess_rules, front_controller_rewrite, parse_htaccess_file, site_rules_fingerprint,
    strip_htaccess_comment, HtaccessCompatibilityRule,
};
use crate::runtime::locator::RuntimePaths;
use regex::Regex;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

// ---------------------------------------------------------------- helpers

/// Parse `htaccess` as if it lived in `<projects>/<relative_dir>/.htaccess`.
fn rule_in(relative_dir: &str, htaccess: &str) -> Option<HtaccessCompatibilityRule> {
    let temp = tempfile::tempdir().unwrap();
    let dir = if relative_dir.is_empty() {
        temp.path().to_path_buf()
    } else {
        temp.path().join(relative_dir)
    };
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(".htaccess"), htaccess).unwrap();
    parse_htaccess_file(temp.path(), &dir.join(".htaccess"))
}

fn rule_for(htaccess: &str) -> HtaccessCompatibilityRule {
    rule_in("site", htaccess).expect("a rule")
}

/// Whether one of the rule's deny patterns refuses `path` (path site).
fn denies(rule: &HtaccessCompatibilityRule, path: &str) -> bool {
    rule.deny_patterns.iter().any(|pattern| {
        Regex::new(&deny_path_regexp(&rule.request_prefix, pattern))
            .unwrap()
            .is_match(path)
    })
}

/// A generated Caddyfile for a projects folder holding `files`
/// (`relative path`, `content`). Returns (path site, domain site, projects dir).
struct Generated {
    _temp: tempfile::TempDir,
    projects: PathBuf,
    path_site: String,
    domain_site: String,
    caddyfile: PathBuf,
}

fn generate(files: &[(&str, &str)]) -> Generated {
    let temp = tempfile::tempdir().unwrap();
    let projects = temp.path().join("projects");
    let config = temp.path().join("config");
    let logs = temp.path().join("logs");
    for dir in [&projects, &config, &logs, &temp.path().join("adminer")] {
        fs::create_dir_all(dir).unwrap();
    }
    for (relative, content) in files {
        let path = projects.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    let paths = RuntimePaths {
        caddy: temp.path().join("caddy"),
        php_cgi: temp.path().join("php-cgi"),
        php_ini: temp.path().join("php.ini"),
        mysql: temp.path().join("mysql"),
        postgresql: temp.path().join("postgres"),
        adminer: temp.path().join("adminer"),
        mysql_data_dir: temp.path().join("mysql-data"),
        postgresql_data_dir: temp.path().join("postgresql-data"),
        logs_dir: logs,
        config_dir: config.clone(),
        projects_dir: projects.clone(),
    };
    let caddyfile = config.join("Caddyfile");
    generate_caddyfile(
        &caddyfile,
        &paths,
        18_092,
        9000,
        &config.join("welcome"),
        true,
        false,
    )
    .unwrap();
    let content = fs::read_to_string(&caddyfile).unwrap();
    let (path_site, domain_site) = content
        .split_once("# Project domains")
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .unwrap();
    Generated {
        _temp: temp,
        projects,
        path_site,
        domain_site,
        caddyfile,
    }
}

/// Caddyfile tokens of one line (bare, "double-quoted" with `\"`, `backtick`).
fn caddy_tokens(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = line.trim().chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        let mut token = String::new();
        if ch == '"' {
            chars.next();
            while let Some(c) = chars.next() {
                if c == '\\' && chars.peek() == Some(&'"') {
                    token.push('"');
                    chars.next();
                } else if c == '"' {
                    break;
                } else {
                    token.push(c);
                }
            }
        } else if ch == '`' {
            chars.next();
            for c in chars.by_ref() {
                if c == '`' {
                    break;
                }
                token.push(c);
            }
        } else {
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                token.push(c);
                chars.next();
            }
        }
        tokens.push(token);
    }
    tokens
}

#[derive(Debug, Default)]
struct Matcher {
    name: String,
    hosts: Vec<String>,
    not_hosts: Vec<String>,
    /// A condition this helper does not model (header, file, ...).
    other: bool,
    path_regexp: Option<String>,
    not_path_regexps: Vec<String>,
    /// `vars_regexp <var> <regexp>`, the var's value template from the site.
    vars_regexp: Option<(String, String)>,
    paths: Vec<String>,
    not_paths: Vec<String>,
}

fn path_pattern_matches(pattern: &str, path: &str) -> bool {
    let (pattern, path) = (pattern.to_lowercase(), path.to_lowercase());
    match pattern.strip_suffix('*') {
        Some(prefix) => path.starts_with(prefix),
        None => path == pattern,
    }
}

impl Matcher {
    fn matches(&self, host: Option<&str>, path: &str) -> bool {
        if self.other {
            return false;
        }
        if !self.hosts.is_empty() && !host.is_some_and(|h| self.hosts.iter().any(|x| x == h)) {
            return false;
        }
        // The path site is reached as localhost.
        if self
            .not_hosts
            .iter()
            .any(|x| x == host.unwrap_or("localhost"))
        {
            return false;
        }
        if let Some(re) = &self.path_regexp {
            if !Regex::new(re).unwrap().is_match(path) {
                return false;
            }
        }
        if self
            .not_path_regexps
            .iter()
            .any(|re| Regex::new(re).unwrap().is_match(path))
        {
            return false;
        }
        if let Some((template, re)) = &self.vars_regexp {
            let label = host.unwrap_or("localhost").split('.').rev().nth(1);
            let value = template
                .replace("{labels.1}", label.unwrap_or(""))
                .replace("{path}", path);
            if !Regex::new(re).unwrap().is_match(&value) {
                return false;
            }
        }
        if !self.paths.is_empty() && !self.paths.iter().any(|p| path_pattern_matches(p, path)) {
            return false;
        }
        !self.not_paths.iter().any(|p| path_pattern_matches(p, path))
    }
}

/// Every top-level matcher block `@name { … }` of a site.
fn matchers(site: &str) -> Vec<Matcher> {
    let lines: Vec<&str> = site.lines().collect();
    let vars: Vec<(String, String)> = lines
        .iter()
        .filter_map(|line| line.strip_prefix("    vars "))
        .filter_map(|rest| rest.split_once(' '))
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if let Some(name) = line
            .strip_prefix("    @")
            .and_then(|rest| rest.strip_suffix(" {"))
        {
            let mut matcher = Matcher {
                name: name.to_string(),
                ..Default::default()
            };
            i += 1;
            while i < lines.len() && lines[i] != "    }" {
                let tokens = caddy_tokens(lines[i]);
                match tokens.first().map(String::as_str) {
                    Some("host") => matcher.hosts.extend(tokens[1..].iter().cloned()),
                    Some("path_regexp") => matcher.path_regexp = tokens.last().cloned(),
                    Some("vars_regexp") => {
                        let template = vars
                            .iter()
                            .find(|(name, _)| *name == tokens[1])
                            .map(|(_, value)| value.clone())
                            .expect("vars_regexp on a variable the site sets");
                        matcher.vars_regexp = Some((template, tokens.last().cloned().unwrap()));
                    }
                    Some("not") if tokens.get(1).map(String::as_str) == Some("path_regexp") => {
                        matcher
                            .not_path_regexps
                            .push(tokens.last().cloned().unwrap())
                    }
                    Some("path") => matcher.paths.extend(tokens[1..].iter().cloned()),
                    Some("not") if tokens.get(1).map(String::as_str) == Some("path") => {
                        matcher.not_paths.extend(tokens[2..].iter().cloned())
                    }
                    Some("not") if tokens.get(1).map(String::as_str) == Some("host") => {
                        matcher.not_hosts.extend(tokens[2..].iter().cloned())
                    }
                    _ => matcher.other = true,
                }
                i += 1;
            }
            out.push(matcher);
        }
        i += 1;
    }
    out
}

/// Matcher names whose `handle` answers 403.
fn deny_matchers(site: &str) -> Vec<Matcher> {
    let lines: Vec<&str> = site.lines().collect();
    let denied: HashSet<String> = lines
        .windows(2)
        .filter(|pair| pair[1].trim() == "respond 403")
        .filter_map(|pair| {
            pair[0]
                .trim()
                .strip_prefix("handle @")
                .and_then(|rest| rest.strip_suffix(" {"))
                .map(str::to_string)
        })
        .collect();
    matchers(site)
        .into_iter()
        .filter(|matcher| denied.contains(&matcher.name))
        .collect()
}

fn site_denies(site: &str, host: Option<&str>, path: &str) -> bool {
    deny_matchers(site)
        .iter()
        .any(|matcher| matcher.matches(host, path))
}

// ------------------------------------------------ passing edge-case tests

#[test]
fn crlf_tabs_and_blank_lines_parse_like_lf() {
    let rule = rule_for(
        "\r\n   \r\nRewriteEngine On\r\n\t<FilesMatch\t\"\\.sql$\">\r\n\t\tRequire all denied\r\n\t</FilesMatch>\r\n\r\n",
    );
    assert!(denies(&rule, "/site/dump.sql"));
    assert!(!denies(&rule, "/site/dump.sql.txt"));
    assert!(!rule.deny_all);
}

#[test]
fn directive_case_does_not_matter() {
    let rule = rule_for(
        "REWRITEENGINE ON\nREWRITERULE ^Secret/ - [nc,F]\n<filesmatch \"\\.LOG$\">\nREQUIRE ALL DENIED\n</FILESMATCH>\n",
    );
    assert!(denies(&rule, "/site/secret/a.txt"));
    assert!(denies(&rule, "/site/deep/error.log"));
    assert!(!denies(&rule, "/site/public/a.txt"));
}

/// Apache has no inline comments: only a line starting with `#` is one.
#[test]
fn only_whole_lines_are_comments() {
    assert_eq!(
        strip_htaccess_comment("  <FilesMatch \"^#.*#$\"> "),
        "<FilesMatch \"^#.*#$\">"
    );
    assert_eq!(strip_htaccess_comment("  # indented comment"), "");
    assert_eq!(strip_htaccess_comment("# whole line"), "");
    assert_eq!(strip_htaccess_comment("\t"), "");
}

#[test]
fn a_deny_never_reaches_a_neighbour_folder() {
    let rule = rule_for("RewriteRule ^ - [F]\n");
    assert!(denies(&rule, "/site/"));
    assert!(denies(&rule, "/site/x/y.php"));
    assert!(!denies(&rule, "/site2/x"));
    assert!(!denies(&rule, "/sitex"));
    assert!(!denies(&rule, "/other/site/x"));

    let generated = generate(&[
        ("site/.htaccess", "Deny from all\n"),
        ("site2/index.php", "<?php"),
    ]);
    assert!(site_denies(&generated.path_site, None, "/site"));
    assert!(site_denies(&generated.path_site, None, "/site/a.php"));
    assert!(!site_denies(&generated.path_site, None, "/site2/index.php"));
    assert!(!site_denies(&generated.path_site, None, "/sitex"));
    assert!(site_denies(
        &generated.domain_site,
        Some("site.localhost"),
        "/"
    ));
    assert!(!site_denies(
        &generated.domain_site,
        Some("site2.localhost"),
        "/"
    ));
}

#[test]
fn regexp_characters_in_folder_names_are_literal() {
    for folder in [
        "a.b",
        "c+d",
        "e(f)",
        "g h",
        "i[j]",
        "k$l",
        "m^n",
        "o|p",
        "ร้านค้า",
        "q\\r",
    ] {
        if folder.contains(['\\', '|']) && cfg!(windows) {
            continue; // a separator or an invalid name character there
        }
        let rule = rule_in(
            folder,
            "<FilesMatch \"\\.sql$\">\nRequire all denied\n</FilesMatch>\n",
        )
        .expect("a rule");
        assert_eq!(rule.deny_patterns.len(), 1, "{folder}");
        assert!(denies(&rule, &format!("/{folder}/x.sql")), "{folder}");
        assert!(!denies(&rule, "/aXb/x.sql"), "{folder}");
        assert!(!denies(&rule, "/c/x.sql"), "{folder}");
    }
}

#[test]
fn caret_dollar_and_empty_patterns() {
    let everything = rule_for("RewriteRule ^ - [F]\n");
    assert!(denies(&everything, "/site/anything"));
    let dollar = rule_for("RewriteRule $ - [F]\n");
    assert!(denies(&dollar, "/site/anything/else"));
    let root_only = rule_for("RewriteRule ^$ - [F]\n");
    assert!(denies(&root_only, "/site/"));
    assert!(!denies(&root_only, "/site/x"));
}

#[test]
fn negated_and_short_rewrite_rules_are_skipped() {
    assert!(rule_in("site", "RewriteRule !^keep - [F]\n").is_none());
    assert!(rule_in(
        "site",
        "RewriteRule\nRewriteRule ^x\nRewriteRule \"\" - [F]\n"
    )
    .is_none());
}

#[test]
fn forbid_and_gone_flags_in_any_spelling() {
    for flags in [
        "[F]",
        "[f]",
        "[L,F]",
        "[F,L,NC]",
        "[G]",
        "[gone]",
        "[forbidden]",
        "[nc,F]",
    ] {
        let rule = rule_in("site", &format!("RewriteRule ^secret - {flags}\n"));
        let rule = rule.unwrap_or_else(|| panic!("{flags}"));
        assert!(denies(&rule, "/site/secret.txt"), "{flags}");
    }
    // A flag that only contains the letter F is not [F].
    assert!(rule_in("site", "RewriteRule ^secret - [NC,FOO]\n").is_none());
}

#[test]
fn stray_and_nested_sections_do_not_leak_denies() {
    let rule = rule_in(
        "site",
        "</Files>\n</FilesMatch>\n<Files a.sql>\n<If \"true\">\nRequire all denied\n</If>\n</Files>\nOptions -Indexes\n",
    )
    .unwrap();
    assert!(rule.deny_patterns.is_empty());
    assert!(!rule.deny_all);

    let limit = rule_in(
        "site",
        "<Limit POST>\nDeny from all\n</Limit>\nOptions -Indexes\n",
    )
    .unwrap();
    assert!(!limit.deny_all);
}

#[test]
fn files_section_without_argument_does_not_panic() {
    for htaccess in [
        "<Files>\nRequire all denied\n</Files>\nOptions -Indexes\n",
        "<FilesMatch>\nRequire all denied\n</FilesMatch>\nOptions -Indexes\n",
        "<FilesMatch \"\">\nRequire all denied\n</FilesMatch>\nOptions -Indexes\n",
        "<Files ~>\nRequire all denied\n</Files>\nOptions -Indexes\n",
    ] {
        let rule = rule_in("site", htaccess).expect("a rule");
        assert!(!rule.deny_all, "{htaccess}");
        for pattern in &rule.deny_patterns {
            assert!(caddy_regexp_usable(&deny_path_regexp("/site", pattern)));
        }
    }
}

#[test]
fn ifmodule_nested_access_lines_inside_files_count() {
    let rule = rule_for(
        "<Files \".user.ini\">\n<IfModule mod_authz_core.c>\nRequire all denied\n</IfModule>\n<IfModule !mod_authz_core.c>\nOrder deny,allow\nDeny from all\n</IfModule>\n</Files>\n",
    );
    assert!(denies(&rule, "/site/.user.ini"));
    assert!(denies(&rule, "/site/sub/.USER.INI"));
    assert!(!denies(&rule, "/site/xuser.ini"));
}

#[test]
fn files_tilde_and_glob_question_mark() {
    let tilde = rule_for("<Files ~ \"\\.(bak|old)$\">\nRequire all denied\n</Files>\n");
    assert!(denies(&tilde, "/site/a.bak"));
    assert!(!denies(&tilde, "/site/a.bak.php"));
    let glob = rule_for("<Files \"db?.sql\">\nRequire all denied\n</Files>\n");
    assert!(denies(&glob, "/site/db1.sql"));
    assert!(!denies(&glob, "/site/db12.sql"));
    assert!(!denies(&glob, "/site/db/.sql"));
}

#[test]
fn backreference_ten_is_one_followed_by_zero() {
    let rule = rule_for("RewriteRule ^(.*)$ index.php?a=$10&b=$1 [L]\n");
    let target = rule.front_controller.clone().unwrap();
    let (_, rewritten) = front_controller_rewrite(&rule, &target, "/site", "fc");
    assert_eq!(rewritten, "/site/index.php?a={re.fc.1}0&b={re.fc.1}");
}

#[test]
fn qsa_needs_a_query_in_the_target() {
    let plain = rule_for("RewriteRule ^(.*)$ index.php [QSA,L]\n");
    let (_, target) = front_controller_rewrite(
        &plain,
        plain.front_controller.as_ref().unwrap(),
        "/site",
        "fc",
    );
    assert_eq!(target, "/site/index.php");

    let with_query = rule_for("RewriteRule ^(.*)$ index.php?a=1&p=$1 [qsa]\n");
    let (_, target) = front_controller_rewrite(
        &with_query,
        with_query.front_controller.as_ref().unwrap(),
        "/site",
        "fc",
    );
    assert_eq!(target, "/site/index.php?a=1&p={re.fc.1}&{query}");
}

#[test]
fn front_controller_capture_regexp_matches_like_apache() {
    for (pattern, path, expected) in [
        ("^(.*)$", "/site/a/b", "a/b"),
        ("(.*)", "/site/a/b", "a/b"),
        ("^api/(.*)$", "/site/api/v1/users", "v1/users"),
        ("([^/]+)$", "/site/a/b", "b"),
    ] {
        let rule = rule_for(&format!("RewriteRule {pattern} index.php?u=$1 [L]\n"));
        let (line, _) = front_controller_rewrite(
            &rule,
            rule.front_controller.as_ref().unwrap(),
            "/site",
            "fc",
        );
        let line = line.expect("a capture matcher");
        let regexp = caddy_tokens(&line).last().cloned().unwrap();
        let captures = Regex::new(&regexp).unwrap().captures(path).unwrap();
        assert_eq!(&captures[1], expected, "{pattern}");
        assert!(!Regex::new(&regexp).unwrap().is_match("/site2/a/b") || pattern.starts_with('('));
    }
}

#[test]
fn caddy_regexp_usable_rejects_what_caddy_cannot_read() {
    assert!(caddy_regexp_usable("(?i)^/site/(?:.*/)?[^/]*?(?:\\.sql$)"));
    for bad in [
        "^a{2}$", "^(?!x)", "^(?<=x)y", "(a)\\1", "^\\p{L}", "(", "[a-",
    ] {
        assert!(!caddy_regexp_usable(bad), "{bad}");
    }
    // Rust reads these, Go (Caddy) refuses them or reads them differently
    // (checked with `caddy validate` 2.11).
    for bad in [
        "^(.++)$", "a*+", "a?+", "a**", "a*??", "(?x)a", "(?u:a)", "(?-u)a", "(?R)a", "a\\<",
        "[a&&b]", "[a[b]]",
    ] {
        assert!(!caddy_regexp_usable(bad), "{bad}");
    }
    for good in [
        "(?i)^/my\\x7Bx\\x7D(?:/|$)",
        "a*?b+?c??",
        "(?P<n>a)(?<m>b)",
        "(?i-s:a)",
        "[[:alpha:]]\\.x",
        "[^\\s\\S]",
        "[]a-]",
        "\\pL\\d\\$",
    ] {
        assert!(caddy_regexp_usable(good), "{good}");
    }
}

#[test]
fn caddy_token_quotes_tokens_with_spaces_quotes_and_backticks() {
    for value in [
        "(?i)^/my site/(?:.*/)?[^/]*?(?:\\.sql$)",
        "/a\"b c",
        "/a`b c",
        "#hash",
        "{",
        "/plain",
    ] {
        let token = caddy_token(value);
        assert_eq!(
            caddy_tokens(&format!("x {token}"))[1],
            value,
            "{value} -> {token}"
        );
    }
}

#[test]
fn matcher_names_stay_unique_for_folders_that_sanitize_alike() {
    let htaccess = "Deny from all\n<FilesMatch \"\\.sql$\">\nRequire all denied\n</FilesMatch>\nRewriteRule ^x - [F]\nRewriteRule ^(.*)$ index.php?u=$1 [QSA]\nDirectoryIndex home.php\nOptions -Indexes\nErrorDocument 404 /404.php\nRewriteRule ^(.+)$ $1.php\n";
    let folders = [
        "a-b",
        "a_b",
        "a.b",
        "a b",
        "a-b/0",
        "a-b/public",
        "a-b_0",
        "1",
        "11",
    ];
    let mut files: Vec<(String, String)> = folders
        .iter()
        .map(|f| (format!("{f}/.htaccess"), htaccess.to_string()))
        .collect();
    files.push(("a-b/public/index.php".into(), "<?php".into()));
    files.push((
        ".htaccess".into(),
        "<Files \"*.log\">\nRequire all denied\n</Files>\n".into(),
    ));
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let generated = generate(&refs);
    for site in [&generated.path_site, &generated.domain_site] {
        let names: Vec<String> = site
            .lines()
            .filter_map(|line| line.trim().strip_prefix('@'))
            .filter_map(|rest| rest.split_whitespace().next().map(str::to_string))
            .collect();
        let unique: HashSet<&String> = names.iter().collect();
        assert_eq!(
            unique.len(),
            names.len(),
            "duplicate matcher names: {names:?}"
        );
    }
    assert_eq!(caddy_matcher_name("/a-b", 3, "Deny"), "htaccessDeny_3_a_b");
    assert_eq!(caddy_matcher_name("/ร้าน", 0, "Deny"), "htaccessDeny_0");
}

#[test]
fn every_generated_regexp_compiles() {
    let generated = generate(&[
        ("x/.htaccess", "<FilesMatch \"\\.(sql|log)$\">\nRequire all denied\n</FilesMatch>\nRewriteRule ^(user)/(.*)\\.yaml$ - [F]\nRewriteRule ^(.*)$ index.php?u=$1 [QSA]\n"),
        ("my site/.htaccess", "<Files \"a b.txt\">\nDeny from all\n</Files>\n"),
    ]);
    for site in [&generated.path_site, &generated.domain_site] {
        for line in site.lines().filter(|l| l.trim().starts_with("path_regexp")) {
            let regexp = caddy_tokens(line).last().cloned().unwrap();
            assert!(Regex::new(&regexp).is_ok(), "{line}");
            assert!(!regexp.contains(['{', '}']), "{line}");
        }
    }
    assert!(site_denies(&generated.path_site, None, "/my site/A B.txt"));
}

#[test]
fn a_projects_root_deny_keeps_the_database_tools() {
    let generated = generate(&[(
        ".htaccess",
        "Deny from all\n<FilesMatch \"\\.php$\">\nRequire all denied\n</FilesMatch>\n",
    )]);
    assert!(site_denies(&generated.path_site, None, "/shop/index.php"));
    assert!(!site_denies(
        &generated.path_site,
        None,
        "/phpmyadmin/index.php"
    ));
    assert!(!site_denies(&generated.path_site, None, "/adminer/"));
}

#[test]
fn public_web_root_denies_apply_with_and_without_the_public_segment() {
    let generated = generate(&[
        ("x/public/index.php", "<?php"),
        (
            "x/public/uploads/.htaccess",
            "<FilesMatch \"\\.php$\">\nRequire all denied\n</FilesMatch>\n",
        ),
    ]);
    let domain = &generated.domain_site;
    assert!(site_denies(
        domain,
        Some("x.localhost"),
        "/uploads/shell.php"
    ));
    assert!(!site_denies(domain, Some("x.localhost"), "/index.php"));
    assert!(!site_denies(
        domain,
        Some("y.localhost"),
        "/uploads/shell.php"
    ));
}

#[test]
fn deep_nesting_is_scanned() {
    let generated = generate(&[("p/a/b/c/d/e/.htaccess", "Deny from all\n")]);
    assert!(site_denies(&generated.path_site, None, "/p/a/b/c/d/e/x"));
    assert!(!site_denies(&generated.path_site, None, "/p/a/b/c/d/x"));
    assert!(site_denies(
        &generated.domain_site,
        Some("p.localhost"),
        "/a/b/c/d/e/x"
    ));
}

#[test]
fn fingerprint_follows_htaccess_and_public_roots() {
    let temp = tempfile::tempdir().unwrap();
    let projects = temp.path();
    fs::create_dir_all(projects.join("x/public")).unwrap();
    let empty = site_rules_fingerprint(projects);
    assert_eq!(empty, site_rules_fingerprint(projects));
    fs::write(projects.join("x/public/index.php"), "<?php").unwrap();
    let with_public = site_rules_fingerprint(projects);
    assert_ne!(empty, with_public);
    fs::create_dir_all(projects.join("x/a/b")).unwrap();
    fs::write(projects.join("x/a/b/.htaccess"), "Deny from all\n").unwrap();
    let with_rule = site_rules_fingerprint(projects);
    assert_ne!(with_public, with_rule);
    fs::write(
        projects.join("x/a/b/.htaccess"),
        "Deny from all\nOptions -Indexes\n",
    )
    .unwrap();
    assert_ne!(with_rule, site_rules_fingerprint(projects));
    // Missing folder: no panic, a stable value.
    let missing = projects.join("missing");
    assert_eq!(
        site_rules_fingerprint(&missing),
        site_rules_fingerprint(&missing)
    );
}

#[test]
fn discovered_rules_are_sorted_longest_prefix_first() {
    let temp = tempfile::tempdir().unwrap();
    for dir in ["a", "a/b", "a/b/c", "zz"] {
        fs::create_dir_all(temp.path().join(dir)).unwrap();
        fs::write(temp.path().join(dir).join(".htaccess"), "Deny from all\n").unwrap();
    }
    let prefixes: Vec<String> = discover_htaccess_rules(temp.path())
        .into_iter()
        .map(|rule| rule.request_prefix)
        .collect();
    assert_eq!(prefixes, ["/a/b/c", "/a/b", "/zz", "/a"]);
}

#[test]
fn domain_labels_and_site_urls_at_the_edges() {
    use crate::projects::{domain_label, site_url, WebPorts};
    let ports = |path, domain| WebPorts { path, domain };
    assert_eq!(domain_label("0"), Some("0".into()));
    assert_eq!(domain_label("a-"), None);
    assert_eq!(domain_label("a--b"), Some("a--b".into()));
    assert_eq!(domain_label("xn--abc"), Some("xn--abc".into()));
    for bad in ["a b", "a\tb", "a\u{0}b", "a/b", "a\\b", "a.localhost", "é"] {
        assert_eq!(domain_label(bad), None, "{bad:?}");
    }
    assert_eq!(
        site_url("shop", ports(8080, 80), true),
        "http://shop.localhost/"
    );
    assert_eq!(
        site_url("my_shop", ports(8080, 80), true),
        "http://localhost:8080/my_shop/",
        "a folder without a domain is served on the web port, not on 80"
    );
    assert_eq!(
        site_url("shop", ports(8080, 80), false),
        "http://localhost:8080/shop/"
    );
}

#[test]
fn project_dir_edge_names() {
    use crate::projects::project_dir;
    let temp = tempfile::tempdir().unwrap();
    fs::create_dir_all(temp.path().join("shop")).unwrap();
    for bad in [
        ".",
        "..",
        ".shop",
        "shop/..",
        "shop\\..",
        "a:b",
        "\0",
        &"x".repeat(256),
    ] {
        assert!(project_dir(temp.path(), bad).is_err(), "{bad:?}");
    }
    assert_eq!(
        project_dir(temp.path(), "shop").unwrap(),
        temp.path().join("shop")
    );
}

/// Validates the adversarial configuration with a real Caddy, when
/// `CHAMP_TEST_CADDY` points at one.
#[test]
fn caddy_accepts_adversarial_htaccess_rules() {
    let Some(caddy) = std::env::var_os("CHAMP_TEST_CADDY") else {
        return;
    };
    let generated = generate(&[
        ("a-b/.htaccess", "Deny from all\nRewriteRule ^(.*)$ index.php?u=$1 [QSA]\n"),
        ("a_b/.htaccess", "<FilesMatch \"\\.sql$\">\nRequire all denied\n</FilesMatch>\n"),
        ("a.b/.htaccess", "RewriteRule ^x - [F]\nErrorDocument 404 \"/a b.php\"\n"),
        ("my site/.htaccess", "<Files \"a b.txt\">\nDeny from all\n</Files>\nRewriteRule ^(.*)$ \"index.php?q=$1\" [QSA]\n"),
        ("q`x/.htaccess", "Options -Indexes\nDirectoryIndex start.php\n"),
        ("x/public/index.php", "<?php"),
        ("x/public/.htaccess", "RewriteRule ^(.*)$ index.php/$1 [L]\n"),
        (".htaccess", "<Files \"*.log\">\nRequire all denied\n</Files>\n"),
    ]);
    let output = std::process::Command::new(caddy)
        .args(["validate", "--adapter", "caddyfile", "--config"])
        .arg(&generated.caddyfile)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "caddy validate failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stderr),
        fs::read_to_string(&generated.caddyfile).unwrap()
    );
}

// ------------------------------------------------------------ real bugs

/// HTML5 Boilerplate's widely copied "block sensitive files" snippet.
#[test]
fn h5bp_sensitive_files_snippet_is_translated() {
    let rule = rule_for(
        "<IfModule mod_authz_core.c>\n    <FilesMatch \"(^#.*#|\\.(bak|conf|dist|fla|in[ci]|log|orig|psd|sh|sql|sw[op])|~)$\">\n        Require all denied\n    </FilesMatch>\n</IfModule>\n",
    );
    assert!(denies(&rule, "/site/backup.sql"));
    assert!(denies(&rule, "/site/logs/error.log"));
}

#[test]
fn utf8_bom_does_not_change_the_first_directive() {
    let rule = rule_for("\u{FEFF}<FilesMatch \"\\.sql$\">\nRequire all denied\n</FilesMatch>\n");
    assert!(!rule.deny_all, "the whole folder is refused");
    assert!(denies(&rule, "/site/dump.sql"));
}

#[test]
fn alternation_with_anchors_in_deny_patterns() {
    let rewrite = rule_for("RewriteRule ^private/|\\.bak$ - [F]\n");
    assert!(denies(&rewrite, "/site/private/a.txt"));
    assert!(
        denies(&rewrite, "/site/data/old.bak"),
        "unanchored alternative lost"
    );

    let files =
        rule_for("<FilesMatch \"\\.bak$|^readme\\.html$\">\nRequire all denied\n</FilesMatch>\n");
    assert!(denies(&files, "/site/a.bak"));
    assert!(
        denies(&files, "/site/readme.html"),
        "anchored alternative lost"
    );
}

#[test]
fn deny_all_with_a_files_allow_exception() {
    let generated = generate(&[(
        "site/uploads/.htaccess",
        "Order deny,allow\nDeny from all\n<FilesMatch \"\\.(jpg|png)$\">\nAllow from all\n</FilesMatch>\n",
    )]);
    assert!(
        !site_denies(&generated.path_site, None, "/site/uploads/logo.png"),
        "allowed image is refused"
    );
    assert!(site_denies(
        &generated.path_site,
        None,
        "/site/uploads/a.php"
    ));
    let domain = &generated.domain_site;
    assert!(!site_denies(
        domain,
        Some("site.localhost"),
        "/uploads/logo.png"
    ));
    assert!(site_denies(
        domain,
        Some("site.localhost"),
        "/uploads/a.php"
    ));

    let granted = rule_in(
        "site",
        "Require all denied\n<Files \"*.png\">\nRequire all granted\n</Files>\n",
    )
    .unwrap();
    assert!(granted.deny_all);
    assert_eq!(granted.allow_patterns.len(), 1);
    // Under `Order allow,deny` a matching Deny wins over every Allow.
    let deny_wins = rule_in(
        "site",
        "Order allow,deny\nDeny from all\n<Files \"*.png\">\nAllow from all\n</Files>\n",
    )
    .unwrap();
    assert!(deny_wins.deny_all);
    assert!(deny_wins.allow_patterns.is_empty());
}

#[test]
fn public_rules_stay_in_public_when_it_is_not_the_web_root() {
    let generated = generate(&[
        ("x/index.php", "<?php"),
        (
            "x/public/.htaccess",
            "<FilesMatch \"\\.php$\">\nRequire all denied\n</FilesMatch>\n",
        ),
    ]);
    let domain = &generated.domain_site;
    assert!(site_denies(domain, Some("x.localhost"), "/public/a.php"));
    assert!(
        !site_denies(domain, Some("x.localhost"), "/index.php"),
        "the project's own index.php is refused"
    );
}

#[test]
fn projects_root_rewrite_deny_on_domains() {
    let generated = generate(&[
        (
            ".htaccess",
            "RewriteRule ^shop/secret\\.txt$ - [F]\nRewriteRule ^lara/public/key\\.txt$ - [F]\n",
        ),
        ("shop/secret.txt", "x"),
        ("blog/shop/secret.txt", "x"),
        ("lara/public/index.php", "<?php"),
    ]);
    let domain = &generated.domain_site;
    assert!(site_denies(domain, Some("lara.localhost"), "/key.txt"));
    assert!(!site_denies(
        domain,
        Some("lara.localhost"),
        "/public/key.txt"
    ));
    assert!(!site_denies(
        domain,
        Some("shop.localhost"),
        "/public/key.txt"
    ));
    assert!(site_denies(&generated.path_site, None, "/shop/secret.txt"));
    assert!(
        site_denies(
            &generated.domain_site,
            Some("shop.localhost"),
            "/secret.txt"
        ),
        "denied on the path site, served on the domain"
    );
    assert!(
        !site_denies(
            &generated.domain_site,
            Some("blog.localhost"),
            "/shop/secret.txt"
        ),
        "blog/shop/secret.txt is refused though Apache serves it"
    );
}

#[test]
fn site_url_encodes_the_folder() {
    let url = crate::projects::path_url("c#", 8080);
    assert_eq!(url, "http://localhost:8080/c%23/");
    let url = crate::projects::path_url("100%", 8080);
    assert_eq!(url, "http://localhost:8080/100%25/");
}

#[test]
fn deny_from_a_host_starting_with_all_is_not_deny_all() {
    for htaccess in [
        "Deny from allegro.pl\n",
        "Require all deniedx\n",
        "Deny from 10.0.0.1\n",
    ] {
        let rule = rule_in("site", htaccess);
        assert!(rule.is_none_or(|rule| !rule.deny_all), "{htaccess}");
    }
    for htaccess in [
        "deny  from\tall\n",
        "Deny from 10.0.0.1 all\n",
        "REQUIRE ALL DENIED\n",
    ] {
        assert!(rule_for(htaccess).deny_all, "{htaccess}");
    }
}

#[test]
fn files_match_tests_the_file_name_only() {
    let rule = rule_for("<FilesMatch \"^config\">\nRequire all denied\n</FilesMatch>\n");
    assert!(denies(&rule, "/site/config.php"));
    assert!(denies(&rule, "/site/deep/Config.yml"));
    let any = rule_for("<FilesMatch \"secret.*\">\nRequire all denied\n</FilesMatch>\n");
    assert!(denies(&any, "/site/my-secret.txt"));
    assert!(!denies(&any, "/site/secret/app.js"));
    assert!(
        !denies(&rule, "/site/config/app.js"),
        "Apache tests the last path segment only"
    );
}

#[test]
fn redirect_flag_with_a_client_error_status_forbids() {
    for flags in ["[R=403,L]", "[R=404]", "[R=410]", "[redirect=451]"] {
        let rule = rule_in("site", &format!("RewriteRule ^secret - {flags}\n"));
        assert!(
            rule.is_some_and(|rule| denies(&rule, "/site/secret.txt")),
            "{flags}"
        );
    }
    for flags in ["[R=301]", "[R]", "[R=500]"] {
        let rule = rule_in("site", &format!("RewriteRule ^secret /x {flags}\n"));
        assert!(
            rule.is_none_or(|rule| rule.deny_patterns.is_empty()),
            "{flags}"
        );
    }
}

#[test]
fn rewrite_engine_off_disables_rewrite_rules() {
    let rule = rule_in("site", "RewriteEngine Off\nRewriteRule ^ - [F]\n");
    assert!(rule.is_none_or(|rule| rule.deny_patterns.is_empty()));
    // One setting for the whole directory: the last one wins, like Apache.
    let off = rule_in(
        "site",
        "RewriteEngine On\nRewriteRule ^(.*)$ index.php?u=$1 [QSA]\nRewriteRule (.*) $1.php\nRewriteEngine off\n<Files a.sql>\nRequire all denied\n</Files>\n",
    )
    .unwrap();
    assert!(off.front_controller.is_none() && !off.extensionless_php);
    assert_eq!(
        off.deny_patterns.len(),
        1,
        "Files denies do not depend on it"
    );
    let on = rule_for("RewriteEngine off\nRewriteEngine on\nRewriteRule ^x - [F]\n");
    assert!(denies(&on, "/site/x"));
}

#[test]
fn index_htm_alone_does_not_make_public_the_domain_root() {
    let generated = generate(&[
        ("x/index.php", "<?php"),
        ("x/public/index.htm", "hi"),
        ("x/public/.htaccess", "RewriteRule ^ index.php [L]\n"),
    ]);
    let public_root = format!(
        "{}/x/public\"",
        generated.projects.to_string_lossy().replace('\\', "/")
    );
    assert!(
        !generated.domain_site.contains(&public_root),
        "front controller rooted at public/ while @publicRoot (index.php/index.html) serves x/"
    );
}

/// Runs `caddy validate` on a generated Caddyfile when `CHAMP_TEST_CADDY` is set.
fn caddy_validates(generated: &Generated) -> Option<bool> {
    let caddy = std::env::var_os("CHAMP_TEST_CADDY")?;
    let output = std::process::Command::new(caddy)
        .args(["validate", "--adapter", "caddyfile", "--config"])
        .arg(&generated.caddyfile)
        .output()
        .unwrap();
    Some(output.status.success())
}

#[test]
fn go_rejected_regexp_syntax_is_dropped() {
    for htaccess in [
        "RewriteRule ^(.++)\\.sql$ - [F]\n",
        "<FilesMatch \"(?x) \\.sql $\">\nRequire all denied\n</FilesMatch>\n",
        "RewriteRule ^(.*+)$ index.php?u=$1 [L]\n",
    ] {
        let generated = generate(&[("site/.htaccess", htaccess), ("site/index.php", "<?php")]);
        if let Some(valid) = caddy_validates(&generated) {
            assert!(valid, "Caddy refuses the whole config for {htaccess:?}");
        }
        for line in generated
            .path_site
            .lines()
            .filter(|line| line.trim().starts_with("path_regexp"))
        {
            let regexp = caddy_tokens(line).last().cloned().unwrap();
            assert!(
                !regexp.contains("++") && !regexp.contains("*+") && !regexp.contains("(?x)"),
                "{htaccess:?} -> {line}"
            );
        }
    }
}

#[test]
fn folders_with_braces_or_percent_keep_their_denies() {
    let rule = rule_in(
        "my{x}",
        "<FilesMatch \"\\.sql$\">\nRequire all denied\n</FilesMatch>\n",
    )
    .expect("a rule");
    assert!(!rule.deny_patterns.is_empty(), "the .sql deny is dropped");
    // Checked live with Caddy 2.11: `path /my{x} /my{x}/*` refuses /my/... and
    // serves /my{x}/...; `path /100% /100%/*` serves /100%25/....
    let generated = generate(&[
        ("my{x}/.htaccess", "Deny from all\n"),
        ("100%/.htaccess", "Deny from all\n"),
    ]);
    for matcher in deny_matchers(&generated.path_site) {
        for path in &matcher.paths {
            assert!(
                !path.contains(['{', '}', '%']),
                "{} uses {path}",
                matcher.name
            );
        }
    }
    // Caddy compares path_regexp with the decoded path.
    assert!(denies(&rule, "/my{x}/dump.sql"));
    assert!(!denies(&rule, "/my/dump.sql"));
    let site = &generated.path_site;
    assert!(site_denies(site, None, "/my{x}/a.txt"));
    assert!(site_denies(site, None, "/100%/a.txt"));
    assert!(!site_denies(site, None, "/my/a.txt"));
    assert!(!site_denies(site, None, "/100/a.txt"));
}

/// Serves the fixed translations with a real Caddy and checks the answers.
/// Live check: `CHAMP_TEST_CADDY=<path to caddy> cargo test --lib
/// edge_case_tests -- --ignored`.
#[test]
#[ignore]
fn caddy_serves_the_fixed_htaccess_rules() {
    let Some(caddy) = std::env::var_os("CHAMP_TEST_CADDY") else {
        eprintln!("CHAMP_TEST_CADDY is not set; skipping");
        return;
    };
    let generated = generate(&[
        // Deny from all with a <FilesMatch> exception (bug 4).
        (
            "site/uploads/.htaccess",
            "Order deny,allow\nDeny from all\n<FilesMatch \"\\.(jpg|png)$\">\nAllow from all\n</FilesMatch>\n",
        ),
        ("site/uploads/logo.png", "png"),
        ("site/uploads/notes.txt", "txt"),
        ("site/index.html", "site"),
        // Projects-root RewriteRule [F] on the domains (bug 6).
        (
            ".htaccess",
            "RewriteRule ^shop/secret\\.txt$ - [F]\nRewriteRule ^lara/public/key\\.txt$ - [F]\n",
        ),
        ("shop/index.html", "shop"),
        ("shop/secret.txt", "secret"),
        ("blog/index.html", "blog"),
        ("blog/shop/secret.txt", "not secret"),
        ("lara/public/index.html", "lara"),
        ("lara/public/key.txt", "key"),
        // public/ rules stay in public/ when it is not the web root (bug 5).
        ("pub/index.html", "pub"),
        ("pub/notes.txt", "notes"),
        (
            "pub/public/.htaccess",
            "<FilesMatch \"\\.txt$\">\nRequire all denied\n</FilesMatch>\n",
        ),
        ("pub/public/a.txt", "a"),
        // Folder names Caddy's `path` matcher misreads (bug 8).
        ("my{x}/.htaccess", "Deny from all\n"),
        ("my{x}/a.txt", "a"),
        ("my/a.txt", "a"),
        ("100%/.htaccess", "Deny from all\n"),
        ("100%/a.txt", "a"),
        (
            "br{a}/.htaccess",
            "<FilesMatch \"\\.sql$|/never\">\nRequire all denied\n</FilesMatch>\nRewriteRule ^(.*)$ index.php?u=$1 [QSA]\nOptions -Indexes\nDirectoryIndex start.php\nErrorDocument 404 /404.html\n",
        ),
        ("br{a}/x.sql", "sql"),
        ("br{a}/x.txt", "txt"),
        // FilesMatch tests the file name only (bug 11).
        (
            "cfg/.htaccess",
            "<FilesMatch \"^config\">\nRequire all denied\n</FilesMatch>\n",
        ),
        ("cfg/config.ini", "ini"),
        ("cfg/config/app.txt", "app"),
        // Go-only syntax never reaches the Caddyfile (bug 7).
        (
            "go/.htaccess",
            "RewriteRule ^(.++)\\.sql$ - [F]\n<FilesMatch \"(?x) \\.sql $\">\nRequire all denied\n</FilesMatch>\nRewriteRule ^(.*+)$ index.php?u=$1 [L]\nRewriteRule ^(?u:a) - [F]\n",
        ),
    ]);
    const PORT: u16 = 18_092;
    let output = std::process::Command::new(&caddy)
        .args(["validate", "--adapter", "caddyfile", "--config"])
        .arg(&generated.caddyfile)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "caddy validate failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stderr),
        fs::read_to_string(&generated.caddyfile).unwrap()
    );
    let mut server = std::process::Command::new(&caddy)
        .args(["run", "--adapter", "caddyfile", "--config"])
        .arg(&generated.caddyfile)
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
        ("localhost", "/site/uploads/logo.png", 200),
        ("localhost", "/site/uploads/LOGO.PNG", 200),
        ("localhost", "/site/uploads/notes.txt", 403),
        ("site.localhost", "/uploads/logo.png", 200),
        ("site.localhost", "/uploads/notes.txt", 403),
        ("localhost", "/shop/secret.txt", 403),
        ("shop.localhost", "/secret.txt", 403),
        ("shop.localhost", "/", 200),
        ("blog.localhost", "/shop/secret.txt", 200),
        ("lara.localhost", "/key.txt", 403),
        ("lara.localhost", "/", 200),
        ("pub.localhost", "/notes.txt", 200),
        ("pub.localhost", "/public/a.txt", 403),
        ("localhost", "/my%7Bx%7D/a.txt", 403),
        ("localhost", "/my{x}/a.txt", 403),
        ("localhost", "/my/a.txt", 200),
        ("localhost", "/100%25/a.txt", 403),
        ("localhost", "/br%7Ba%7D/x.sql", 403),
        ("localhost", "/br%7Ba%7D/x.txt", 200),
        ("localhost", "/cfg/config.ini", 403),
        ("localhost", "/cfg/config/app.txt", 200),
    ]
    .map(|(host, path, expected)| (host, path, expected, status_of(host, path)));
    let _ = server.kill();
    let _ = server.wait();
    let failures: Vec<String> = results
        .iter()
        .filter(|(_, _, expected, actual)| expected != actual)
        .map(|(host, path, expected, actual)| format!("{host}{path}: {actual}, want {expected}"))
        .collect();
    assert!(
        failures.is_empty(),
        "{failures:#?}\n{}",
        fs::read_to_string(&generated.caddyfile).unwrap()
    );
}

#[test]
fn an_htaccess_in_an_old_code_page_still_denies() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("shop");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(".htaccess");
    // A Thai comment saved as TIS-620.
    fs::write(
        &path,
        b"# \xcb\xe9\xd2\xc1\xe0\xa2\xe9\xd2\nDeny from all\n",
    )
    .unwrap();
    let rule = parse_htaccess_file(temp.path(), &path).expect("the deny rule is kept");
    assert!(rule.deny_all);
}

/// A folder link: a symlink on Unix, a junction (no privilege needed) on Windows.
fn link_folder(target: &std::path::Path, link: &std::path::Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    {
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success());
    }
}

#[test]
fn a_linked_project_keeps_its_htaccess_rules_and_deeper_links_are_not_walked() {
    let temp = tempfile::tempdir().unwrap();
    let projects = temp.path().join("projects");
    let elsewhere = temp.path().join("elsewhere");
    fs::create_dir_all(&projects).unwrap();
    fs::create_dir_all(elsewhere.join("private")).unwrap();
    fs::write(elsewhere.join("private/.htaccess"), "Deny from all\n").unwrap();
    link_folder(&elsewhere, &projects.join("shop"));
    // A cycle inside the project must not be walked.
    link_folder(&elsewhere, &elsewhere.join("loop"));

    let rules = discover_htaccess_rules(&projects);
    let prefixes: Vec<&str> = rules.iter().map(|r| r.request_prefix.as_str()).collect();
    assert_eq!(prefixes, ["/shop/private"]);
    assert!(rules[0].deny_all);
}

#[test]
fn an_error_document_message_is_not_a_path() {
    for message in ["\"Page not found\"", "Sorry, nothing here", "Missing"] {
        let rule = rule_in(
            "site",
            &format!("Options -Indexes\nErrorDocument 404 {message}\n"),
        )
        .unwrap();
        assert_eq!(rule.error_404, None, "{message}");
    }
    let rule = rule_for("ErrorDocument 404 \"/a b.php\"\n");
    assert_eq!(rule.error_404.as_deref(), Some("/site/a b.php"));
}
