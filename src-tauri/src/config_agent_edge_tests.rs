//! Adversarial edge-case tests for settings, ports, the agent connector's
//! pure helpers, ngrok domain normalization, env profiles, php.ini helpers,
//! and add-on / background task validation.

use crate::config::{AppSettings, CustomAddon, ProjectWorker};
use crate::process::ServiceType;
use serde_json::{json, Value};

// --- settings: serde defaults and migrations ----------------------------------

fn parse(text: &str) -> Result<AppSettings, serde_json::Error> {
    serde_json::from_str(text)
}

#[test]
fn an_empty_object_is_all_defaults() {
    let settings = parse("{}").unwrap();
    let defaults = AppSettings::default();
    assert_eq!(settings.web_port, defaults.web_port);
    assert_eq!(settings.https_port, defaults.https_port);
    assert_eq!(settings.agent_connector_port, defaults.agent_connector_port);
    assert!(settings.project_domains);
    assert!(settings.sound_enabled);
    assert!(settings.addons.services.is_empty());
    assert!(settings.workers.is_empty());
}

#[test]
fn unknown_fields_and_removed_addon_keys_are_ignored() {
    let settings = parse(
        r#"{
            "web_port": 8081,
            "some_future_field": {"deep": [1, 2, 3]},
            "addons": { "memcached_enabled": true, "memcached_port": 11211, "whatever": null }
        }"#,
    )
    .unwrap();
    assert_eq!(settings.web_port, 8081);
    assert!(settings.addons.services.is_empty());
    assert!(!settings.addons.enabled("memcached"));
}

#[test]
fn flat_pre_1_5_addon_keys_are_migrated() {
    let settings = parse(
        r#"{ "addons": {
            "redis_enabled": true, "redis_port": 6380,
            "mailpit_smtp_port": 2525,
            "meilisearch_enabled": false
        } }"#,
    )
    .unwrap();
    let addons = &settings.addons;
    assert!(addons.enabled("redis"));
    assert_eq!(addons.port("redis", "main", 6379), 6380);
    // A port alone migrates as a disabled entry, the other role at default.
    assert!(!addons.enabled("mailpit"));
    assert_eq!(addons.port("mailpit", "smtp", 1025), 2525);
    assert_eq!(addons.port("mailpit", "web", 8025), 8025);
    // `enabled: false` alone still creates an entry with no ports.
    assert!(addons.services.contains_key("meilisearch"));
    assert!(addons.services["meilisearch"].ports.is_empty());
}

#[test]
fn flat_keys_with_null_values_are_treated_as_absent() {
    let settings = parse(r#"{ "addons": { "redis_enabled": null, "redis_port": null } }"#).unwrap();
    assert!(!settings.addons.services.contains_key("redis"));
}

#[test]
fn the_new_shape_wins_over_stray_flat_keys() {
    let settings = parse(
        r#"{ "addons": {
            "services": { "redis": { "enabled": false, "ports": { "main": 7000 } } },
            "redis_enabled": true, "redis_port": 6380
        } }"#,
    )
    .unwrap();
    assert!(!settings.addons.enabled("redis"));
    assert_eq!(settings.addons.port("redis", "main", 6379), 7000);
}

#[test]
fn migrated_settings_save_in_the_new_shape_only() {
    let settings = parse(r#"{ "addons": { "redis_enabled": true } }"#).unwrap();
    let saved = serde_json::to_value(&settings).unwrap();
    assert!(saved["addons"].get("redis_enabled").is_none());
    assert_eq!(saved["addons"]["services"]["redis"]["enabled"], true);
    // And the saved shape reads back identically.
    let again: AppSettings = serde_json::from_value(saved).unwrap();
    assert_eq!(again.addons, settings.addons);
}

#[test]
fn addon_config_with_missing_or_partial_nested_objects_uses_defaults() {
    let settings =
        parse(r#"{ "addons": { "services": { "redis": {}, "mailpit": { "enabled": true } } } }"#)
            .unwrap();
    assert!(!settings.addons.enabled("redis"));
    assert!(settings.addons.enabled("mailpit"));
    assert_eq!(settings.addons.port("mailpit", "web", 8025), 8025);
    // A custom add-on without the optional fields.
    let settings = parse(
        r#"{ "addons": { "custom": [ { "id": "valkey", "name": "Valkey", "command": "/x", "port": 6390 } ] } }"#,
    )
    .unwrap();
    let custom = settings.addons.custom("valkey").unwrap();
    assert!(custom.args.is_empty());
    assert!(!custom.enabled && !custom.web);
}

#[test]
fn wrong_types_and_out_of_range_numbers_fail_the_parse() {
    // `try_load` backs such a file up to `.json.corrupt` and uses defaults.
    for text in [
        r#"{ "web_port": null }"#,
        r#"{ "web_port": "8080" }"#,
        r#"{ "web_port": 70000 }"#,
        r#"{ "web_port": -1 }"#,
        r#"{ "web_port": 8080.5 }"#,
        r#"{ "web_port": 18446744073709551616 }"#,
        r#"{ "addons": null }"#,
        r#"{ "addons": { "redis_port": 65536 } }"#,
        r#"{ "workers": {} }"#,
        r#"["8080"]"#,
        r#"null"#,
    ] {
        assert!(parse(text).is_err(), "{text}");
    }
    // serde's derived structs also accept a sequence; an empty one is defaults.
    assert_eq!(parse("[]").unwrap().web_port, 8080);
}

#[test]
fn a_duplicate_key_is_rejected_rather_than_silently_merged() {
    assert!(parse(r#"{ "web_port": 8081, "web_port": 8082 }"#).is_err());
}

// --- settings: validation -----------------------------------------------------

#[test]
fn the_highest_port_is_valid() {
    let settings = AppSettings {
        web_port: 65535,
        ..Default::default()
    };
    assert!(settings.check().is_ok());
}

#[test]
fn every_core_port_of_zero_is_rejected_once() {
    for field in 0..5 {
        let mut settings = AppSettings::default();
        match field {
            0 => settings.web_port = 0,
            1 => settings.php_port = 0,
            2 => settings.mysql_port = 0,
            3 => settings.postgresql_port = 0,
            _ => settings.https_port = 0,
        }
        let error = settings.check().unwrap_err();
        assert!(error.contains("greater than 0"), "{field}: {error}");
        // Zero is not also reported as a duplicate.
        assert!(!error.contains("unique"), "{field}: {error}");
    }
    let settings = AppSettings {
        web_port: 0,
        php_port: 0,
        ..Default::default()
    };
    let error = settings.check().unwrap_err();
    assert_eq!(error.matches("greater than 0").count(), 1, "{error}");
    assert!(!error.contains("unique"), "{error}");
}

#[test]
fn https_and_web_on_the_same_port_are_rejected() {
    let settings = AppSettings {
        https_port: 8080,
        ..Default::default()
    };
    let error = settings.check().unwrap_err();
    assert!(
        error.contains("HTTP/Web") && error.contains("HTTPS"),
        "{error}"
    );
}

#[test]
fn three_way_duplicates_name_every_pair() {
    let settings = AppSettings {
        php_port: 8080,
        mysql_port: 8080,
        ..Default::default()
    };
    let error = settings.check().unwrap_err();
    assert_eq!(error.matches("Ports must be unique").count(), 3, "{error}");
}

#[test]
fn a_disabled_connector_or_addon_may_share_a_port() {
    let mut settings = AppSettings {
        agent_connector_port: 8080,
        ..Default::default()
    };
    settings.addons.set_port("redis", "main", 8080);
    settings.addons.set_port("redis", "main", 3306);
    settings
        .addons
        .custom
        .push(custom_addon("valkey", 9000, false));
    assert!(settings.check().is_ok());
}

#[test]
fn an_enabled_addon_clashing_with_the_enabled_connector_is_rejected() {
    let mut settings = AppSettings {
        agent_connector_enabled: true,
        agent_connector_port: 6379,
        ..Default::default()
    };
    settings.addons.set_enabled("redis", true);
    let error = settings.check().unwrap_err();
    assert!(
        error.contains("AI agent connector") && error.contains("Redis"),
        "{error}"
    );
}

#[test]
fn two_roles_of_one_addon_on_the_same_port_are_rejected() {
    let mut settings = AppSettings::default();
    settings.addons.set_enabled("mailpit", true);
    settings.addons.set_port("mailpit", "web", 1025);
    let error = settings.check().unwrap_err();
    assert!(
        error.contains("Mailpit SMTP") && error.contains("Mailpit web"),
        "{error}"
    );
}

#[test]
fn an_enabled_custom_addon_on_a_core_port_or_zero_is_rejected() {
    let mut settings = AppSettings::default();
    settings
        .addons
        .custom
        .push(custom_addon("valkey", 3306, true));
    assert!(settings.check().unwrap_err().contains("MySQL"));

    let mut settings = AppSettings::default();
    settings.addons.custom.push(custom_addon("valkey", 0, true));
    assert!(settings.check().unwrap_err().contains("Add-on port"));
}

#[test]
fn two_enabled_custom_addons_on_one_port_are_rejected() {
    let mut settings = AppSettings::default();
    settings.addons.custom.push(custom_addon("one", 7001, true));
    settings.addons.custom.push(custom_addon("two", 7001, true));
    assert!(settings.check().unwrap_err().contains("unique"));
}

#[test]
fn an_enabled_connector_on_port_zero_is_rejected() {
    let settings = AppSettings {
        agent_connector_enabled: true,
        agent_connector_port: 0,
        ..Default::default()
    };
    assert!(settings.check().is_err());
}

#[test]
fn a_bad_ngrok_domain_blocks_saving_and_a_messy_good_one_does_not() {
    for bad in ["foo", "foo..app", "foo.app:443", "*.foo.app", "bücher.app"] {
        let settings = AppSettings {
            ngrok_domain: bad.to_string(),
            ..Default::default()
        };
        assert!(settings.check().is_err(), "{bad}");
    }
    let settings = AppSettings {
        ngrok_domain: "  HTTPS://Top-Deadly-Squirrel.ngrok-free.app/path  ".to_string(),
        ..Default::default()
    };
    assert!(settings.check().is_ok());
}

// --- ngrok domains --------------------------------------------------------------

use crate::tunnel::normalize_ngrok_domain;

#[test]
fn ngrok_domains_are_cleaned_up() {
    for (input, expected) in [
        ("", ""),
        ("   ", ""),
        ("\t\n", ""),
        ("Foo.NGROK.app", "foo.ngrok.app"),
        ("https://foo.ngrok.app", "foo.ngrok.app"),
        ("HTTP://foo.ngrok.app/", "foo.ngrok.app"),
        ("https://foo.ngrok.app/some/path", "foo.ngrok.app"),
        ("xn--bcher-kva.example", "xn--bcher-kva.example"),
        ("a1.b2", "a1.b2"),
    ] {
        assert_eq!(
            normalize_ngrok_domain(input).as_deref(),
            Ok(expected),
            "{input:?}"
        );
    }
}

#[test]
fn ngrok_domains_reject_what_is_not_a_host_name() {
    for input in [
        "foo",
        "https://",
        "/foo.app",
        "foo.app.",
        ".foo.app",
        "foo..app",
        "foo.app:443",
        "*.foo.app",
        "-foo.app",
        "foo-.app",
        "foo_bar.app",
        "foo.app?x=1",
        "foo.app#top",
        "user@foo.app",
        "ftp://foo.app",
        "foo bar.app",
        "bücher.app",
        "ＦＯＯ.app",
    ] {
        assert!(normalize_ngrok_domain(input).is_err(), "{input:?}");
    }
}

#[test]
fn ngrok_domain_label_and_host_length_limits() {
    let label63 = "a".repeat(63);
    let label64 = "a".repeat(64);
    assert!(normalize_ngrok_domain(&format!("{label63}.app")).is_ok());
    assert!(normalize_ngrok_domain(&format!("{label64}.app")).is_err());
    // 4 labels of 63 + 3 dots = 255 > 253.
    let long = [label63.as_str(); 4].join(".");
    assert!(normalize_ngrok_domain(&long).is_err());
    // 61 + 1 + 63*3 + 3 = 253 exactly.
    let exact = format!("{}.{}", "a".repeat(61), [label63.as_str(); 3].join("."));
    assert_eq!(exact.len(), 253);
    assert!(normalize_ngrok_domain(&exact).is_ok());
}

#[test]
fn ngrok_domain_errors_echo_the_trimmed_input() {
    let error = normalize_ngrok_domain("  not a domain  ").unwrap_err();
    assert!(error.starts_with("\"not a domain\""), "{error}");
}

// --- agent: bearer token and headers ---------------------------------------------

use crate::agent::http::check_headers;
use crate::agent::token::constant_time_eq;
use hyper::header::{HeaderMap, HeaderValue, AUTHORIZATION, ORIGIN};
use hyper::StatusCode;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn auth(value: HeaderValue) -> HeaderMap {
    let mut map = HeaderMap::new();
    map.insert(AUTHORIZATION, value);
    map
}

fn auth_str(value: &str) -> HeaderMap {
    auth(HeaderValue::from_str(value).unwrap())
}

#[test]
fn bearer_spacing_variants() {
    // Extra spaces around the credentials are trimmed.
    assert!(check_headers(&auth_str(&format!("Bearer  {TOKEN}")), TOKEN).is_ok());
    assert!(check_headers(&auth_str(&format!("Bearer {TOKEN}   ")), TOKEN).is_ok());
    assert!(check_headers(&auth_str(&format!("BEARER {TOKEN}")), TOKEN).is_ok());
    // A tab is not the separator RFC 9110 uses.
    assert!(check_headers(&auth_str(&format!("Bearer\t{TOKEN}")), TOKEN).is_err());
    // Leading space before the scheme makes the scheme empty.
    assert!(check_headers(&auth_str(&format!(" Bearer {TOKEN}")), TOKEN).is_err());
}

#[test]
fn near_miss_credentials_are_refused() {
    for value in [
        "Bearer".to_string(),
        "Bearer ".to_string(),
        format!("Bearer {}", &TOKEN[..63]),
        format!("Bearer {TOKEN}0"),
        format!("Bearer {TOKEN} extra"),
        format!("Bearer {}", TOKEN.to_uppercase()),
        format!("Bearer {TOKEN},Bearer {TOKEN}"),
        format!("Bearer=\"{TOKEN}\""),
        format!("Token {TOKEN}"),
        format!("Bearer {}", "x".repeat(16 * 1024)),
    ] {
        let result = check_headers(&auth_str(&value), TOKEN);
        assert_eq!(
            result.unwrap_err().0,
            StatusCode::UNAUTHORIZED,
            "{}",
            &value[..value.len().min(80)]
        );
    }
}

#[test]
fn non_ascii_authorization_is_refused_not_panicking() {
    let value = HeaderValue::from_bytes(format!("Bearer {TOKEN}é").as_bytes()).unwrap();
    assert_eq!(
        check_headers(&auth(value), TOKEN).unwrap_err().0,
        StatusCode::UNAUTHORIZED
    );
    let value = HeaderValue::from_bytes(&[b'B', 0xff, 0xfe]).unwrap();
    assert!(check_headers(&auth(value), TOKEN).is_err());
}

#[test]
fn any_origin_header_is_refused_first() {
    for origin in ["null", "", "http://127.0.0.1:47823", "file://"] {
        let mut map = auth_str(&format!("Bearer {TOKEN}"));
        map.insert(ORIGIN, HeaderValue::from_str(origin).unwrap());
        assert_eq!(
            check_headers(&map, TOKEN).unwrap_err().0,
            StatusCode::FORBIDDEN,
            "{origin:?}"
        );
    }
    // Forbidden wins over a missing token too.
    let mut map = HeaderMap::new();
    map.insert(ORIGIN, HeaderValue::from_static("null"));
    assert_eq!(
        check_headers(&map, TOKEN).unwrap_err().0,
        StatusCode::FORBIDDEN
    );
}

#[test]
fn only_the_first_authorization_header_counts() {
    let mut map = HeaderMap::new();
    map.append(AUTHORIZATION, HeaderValue::from_static("Bearer wrong"));
    map.append(
        AUTHORIZATION,
        HeaderValue::from_str(&format!("Bearer {TOKEN}")).unwrap(),
    );
    assert!(check_headers(&map, TOKEN).is_err());
}

#[test]
fn constant_time_eq_edges() {
    assert!(constant_time_eq(b"", b""));
    assert!(!constant_time_eq(b"", b"a"));
    assert!(!constant_time_eq(b"a", b""));
    assert!(!constant_time_eq(b"abc", b"abcd"));
    assert!(!constant_time_eq(b"abcd", b"abc"));
    assert!(!constant_time_eq(b"abc", b"abd"));
    assert!(!constant_time_eq(&[0x00], &[0x80]));
    assert!(constant_time_eq(&[0xff; 64], &[0xff; 64]));
    let mut other = [0xff_u8; 64];
    other[63] = 0xfe;
    assert!(!constant_time_eq(&[0xff; 64], &other));
}

// --- agent: database names and lists ----------------------------------------------

use crate::agent::database::{parse_database_list, parse_engine, validate_database_name};

#[test]
fn database_names_at_and_past_the_limits() {
    assert!(validate_database_name(&"a".repeat(63)).is_ok());
    assert!(validate_database_name(&"a".repeat(64)).is_err());
    assert!(validate_database_name(&format!("_{}", "1".repeat(62))).is_ok());
    for ok in [
        "_",
        "_1",
        "a",
        "A_B_9",
        "select",
        "drop",
        "TABLE",
        "information_schema",
    ] {
        assert!(validate_database_name(ok).is_ok(), "{ok}");
    }
    for bad in [
        "",
        "1app",
        "9",
        "my-app",
        "my app",
        "my.app",
        "café",
        "ａｂｃ",
        "a`b",
        "a\"b",
        "a;b",
        "a\0",
        "a\n",
        "ก",
        "a$",
    ] {
        assert!(validate_database_name(bad).is_err(), "{bad:?}");
    }
    // 63 multi-byte characters are well over 63 bytes and also not ASCII.
    assert!(validate_database_name(&"é".repeat(31)).is_err());
}

#[test]
fn database_lists_drop_system_names_blank_lines_and_carriage_returns() {
    let mysql = "information_schema\r\nmysql\r\nZeta\r\n\r\n  alpha  \r\nperformance_schema\r\nsys\r\nBeta\r\n";
    assert_eq!(
        parse_database_list(ServiceType::MySQL, mysql),
        vec!["alpha", "Beta", "Zeta"]
    );
    // PostgreSQL keeps MySQL's system names and drops only `postgres`.
    assert_eq!(
        parse_database_list(ServiceType::PostgreSQL, "postgres\nmysql\nsys\napp\n"),
        vec!["app", "mysql", "sys"]
    );
    assert!(parse_database_list(ServiceType::MySQL, "").is_empty());
    assert!(parse_database_list(ServiceType::MySQL, "\n\n\r\n").is_empty());
}

#[test]
fn database_engine_argument_edges() {
    let active = ServiceType::PostgreSQL;
    assert_eq!(parse_engine(&json!({}), active), Ok(active));
    assert_eq!(parse_engine(&json!({ "engine": "" }), active), Ok(active));
    assert_eq!(parse_engine(&json!({ "engine": null }), active), Ok(active));
    // A non-string engine is treated like no engine.
    assert_eq!(parse_engine(&json!({ "engine": 5 }), active), Ok(active));
    assert_eq!(parse_engine(&Value::Null, active), Ok(active));
    assert_eq!(parse_engine(&json!("mysql"), active), Ok(active));
    assert_eq!(
        parse_engine(&json!({ "engine": "mysql" }), active),
        Ok(ServiceType::MySQL)
    );
    for bad in ["MySQL", " mysql", "postgres", "pgsql", "mariadb"] {
        assert!(
            parse_engine(&json!({ "engine": bad }), active).is_err(),
            "{bad}"
        );
    }
}

// --- agent: tool argument helpers --------------------------------------------------

use crate::agent::control::{bool_arg, port_arg, required_str};
use crate::agent::extended::{arg_str, extract_links, valid_mail_id};

#[test]
fn port_arguments() {
    assert_eq!(port_arg(&json!({}), "p"), Ok(None));
    assert_eq!(port_arg(&json!({ "p": null }), "p"), Ok(None));
    assert_eq!(port_arg(&Value::Null, "p"), Ok(None));
    assert_eq!(port_arg(&json!({ "p": 1024 }), "p"), Ok(Some(1024)));
    assert_eq!(port_arg(&json!({ "p": 65535 }), "p"), Ok(Some(65535)));
    for bad in [
        json!(1023),
        json!(0),
        json!(65536),
        json!(-1),
        json!(8080.0),
        json!(8080.5),
        json!("8080"),
        json!(true),
        json!([8080]),
        json!({ "port": 8080 }),
        json!(u64::MAX),
    ] {
        assert!(port_arg(&json!({ "p": bad }), "p").is_err(), "{bad}");
    }
}

#[test]
fn bool_and_string_arguments() {
    assert_eq!(bool_arg(&json!({ "b": true }), "b"), Ok(Some(true)));
    assert_eq!(bool_arg(&json!({ "b": null }), "b"), Ok(None));
    for bad in [json!("true"), json!(1), json!(0), json!("")] {
        assert!(bool_arg(&json!({ "b": bad }), "b").is_err(), "{bad}");
    }
    assert_eq!(required_str(&json!({ "s": "  8.4  " }), "s"), Ok("8.4"));
    for bad in [
        json!({}),
        json!({ "s": "" }),
        json!({ "s": " \t\n" }),
        json!({ "s": 8.4 }),
        json!({ "s": null }),
        json!("s"),
    ] {
        assert!(required_str(&bad, "s").is_err(), "{bad}");
    }
    assert_eq!(
        arg_str(&json!({ "s": "\u{3000}x\u{3000}" }), "s"),
        Some("x")
    );
    assert_eq!(arg_str(&json!({ "s": "\u{3000}" }), "s"), None);
}

#[test]
fn mail_ids() {
    assert!(valid_mail_id("latest"));
    assert!(valid_mail_id(&"a".repeat(64)));
    for bad in [
        String::new(),
        "a".repeat(65),
        "../x".to_string(),
        "a/b".to_string(),
        "a?b".to_string(),
        "a b".to_string(),
        "é".to_string(),
        "%2e%2e".to_string(),
    ] {
        assert!(!valid_mail_id(&bad), "{bad}");
    }
}

#[test]
fn link_extraction_edges() {
    assert!(extract_links(&[]).is_empty());
    assert!(extract_links(&["", "no links", "httpx://a.b", "http:/a", "https://"]).is_empty());
    assert_eq!(
        extract_links(&[
            "See https://a.test/x?y=1&amp;z=2. And (http://b.test/p), <a href=\"https://c.test\">c</a>"
        ]),
        vec![
            "https://a.test/x?y=1&z=2",
            "http://b.test/p",
            "https://c.test"
        ]
    );
    // Duplicates across texts collapse; non-ASCII around links does not panic.
    assert_eq!(
        extract_links(&["ดูที่ https://a.test/ก ครับ", "https://a.test/ก"]),
        vec!["https://a.test/ก"]
    );
    // The cap holds.
    let many: String = (0..80).map(|i| format!("https://h{i}.test ")).collect();
    assert_eq!(extract_links(&[many.as_str()]).len(), 50);
    // "http" at the very end of the text does not slice past the end.
    assert!(extract_links(&["xhttp"]).is_empty());
}

// --- php.ini values ------------------------------------------------------------------

use crate::php_settings::{
    rescue_user_lines, validate_ini_value, with_ini_value, MANAGED_BEGIN, MANAGED_END, USER_BEGIN,
    USER_END,
};

#[test]
fn ini_values_refuse_unsafe_characters() {
    for bad in [
        "1G\n2G",
        "1G\rx",
        "a\0b",
        "a\tb",
        "a\u{7f}",
        "a\u{85}b",
        "\"512M\"",
        "512M ; comment",
        "x;",
    ] {
        assert!(validate_ini_value("memory_limit", bad).is_err(), "{bad:?}");
    }
    assert!(validate_ini_value("memory_limit", &"1".repeat(201)).is_err());
    assert!(validate_ini_value("memory_limit", &"1".repeat(200)).is_ok());
    // The length limit is after trimming.
    assert!(validate_ini_value("memory_limit", &format!("  {}  ", "1".repeat(200))).is_ok());
}

#[test]
fn ini_keys_must_be_listed_exactly() {
    for bad in [
        "Memory_Limit",
        " memory_limit",
        "memory_limit ",
        "extension",
        "auto_prepend_file",
        "sendmail_path",
        "opcache.preload",
        "",
    ] {
        assert!(validate_ini_value(bad, "1").is_err(), "{bad:?}");
    }
}

#[test]
fn ini_values_are_quoted_unless_bare_constants() {
    assert_eq!(
        validate_ini_value("memory_limit", " 512M ").unwrap(),
        "512M"
    );
    assert_eq!(validate_ini_value("memory_limit", "-1").unwrap(), "-1");
    assert_eq!(
        validate_ini_value("error_reporting", "E_ALL & ~E_DEPRECATED").unwrap(),
        "E_ALL & ~E_DEPRECATED"
    );
    assert_eq!(
        validate_ini_value("date.timezone", "Asia/Bangkok").unwrap(),
        "\"Asia/Bangkok\""
    );
    assert_eq!(
        validate_ini_value("intl.default_locale", "th_TH@calendar=buddhist").unwrap(),
        "\"th_TH@calendar=buddhist\""
    );
    assert_eq!(
        validate_ini_value("session.name", "ไทย").unwrap(),
        "\"ไทย\""
    );
    // Empty means "remove the line" in set_ini.
    assert_eq!(validate_ini_value("memory_limit", "   ").unwrap(), "");
}

#[test]
fn ini_values_never_produce_a_php_syntax_error() {
    // Each was run through PHP 8.5 (`php -n -c t.ini`) as `memory_limit = <v>`
    // followed by `max_input_vars = 4321`: PHP printed "syntax error" and
    // max_input_vars stayed 1000.
    for value in ["(", ")", "!", "|", "~", "^", "1G (x", "E_ALL &", "(E_ALL"] {
        let written = validate_ini_value("memory_limit", value);
        if let Ok(written) = written {
            assert!(
                written.starts_with('"'),
                "{value:?} is written bare as {written:?}"
            );
        }
    }
}

#[test]
fn with_ini_value_edge_cases() {
    // Every spelling of the key collapses into one line where the first was.
    let content = "; c\nMEMORY_LIMIT=1G\nfoo = 1\n memory_limit = 2G \n";
    assert_eq!(
        with_ini_value(content, "memory_limit", Some("3G")),
        "; c\nmemory_limit = 3G\nfoo = 1\n"
    );
    // Removing a key that is absent changes only the trailing newline.
    assert_eq!(with_ini_value("a = 1", "b", None), "a = 1\n");
    // Commented and section lines are never touched.
    assert_eq!(
        with_ini_value("; memory_limit = 1G\n[PHP]\n", "memory_limit", Some("2G")),
        "; memory_limit = 1G\n[PHP]\nmemory_limit = 2G\n"
    );
    // CRLF input, empty input, trailing blank lines.
    assert_eq!(
        with_ini_value("a = 1\r\nb = 2\r\n", "a", Some("3")),
        "a = 3\nb = 2\n"
    );
    assert_eq!(with_ini_value("", "a", Some("1")), "a = 1\n");
    assert_eq!(
        with_ini_value("x = 1\n\n\n", "a", Some("1")),
        "x = 1\na = 1\n"
    );
    // A key that merely starts with the name is a different key.
    assert_eq!(
        with_ini_value("memory_limit_x = 1\n", "memory_limit", None),
        "memory_limit_x = 1\n"
    );
}

#[test]
fn rescue_user_lines_edges() {
    // Nothing old, nothing rescued.
    assert_eq!(rescue_user_lines("", "a = 1"), Default::default());
    // Legacy file: changed values and extensions, case-insensitive dedup.
    let old = "memory_limit = 1G\nextension=gd\nExtension = \"php_gd.dll\"\nerror_log = C:/x\nxdebug.mode = debug\nmax_input_vars = 9\nmax_input_vars = 9\n";
    let new = "memory_limit=1G\nerror_log = D:/y\n";
    let rescued = rescue_user_lines(old, new);
    assert_eq!(rescued.extensions, vec!["gd"]);
    assert_eq!(rescued.lines, vec!["max_input_vars = 9"]);
    // An unterminated managed block swallows the rest instead of rescuing it.
    let old = format!("a = 1\n{MANAGED_BEGIN}\nb = 2\n");
    assert_eq!(rescue_user_lines(&old, "").lines, vec!["a = 1"]);
    // Lines between both block kinds are CHAMP's; outside are the user's.
    let old = format!(
        "{MANAGED_BEGIN}\nextension=curl\n{MANAGED_END}\nmine = 1\n{USER_BEGIN}\nuser = 2\n{USER_END}\nextension=intl\r\n"
    );
    let rescued = rescue_user_lines(&old, "");
    assert_eq!(rescued.lines, vec!["mine = 1"]);
    assert_eq!(rescued.extensions, vec!["intl"]);
}

// --- env profiles ------------------------------------------------------------------

use crate::envprofile::{bucket_name, database_name_for};

#[test]
fn database_names_from_any_folder_pass_validation() {
    for folder in [
        "",
        "-",
        "my-shop",
        "123",
        "ร้านค้า",
        "a b.c",
        "_",
        "Shop",
        &"x".repeat(100),
        &"9".repeat(100),
        &"ก".repeat(100),
        "😀",
    ] {
        let name = database_name_for(folder);
        assert!(
            validate_database_name(&name).is_ok(),
            "{folder:?} -> {name:?}"
        );
    }
    assert_eq!(database_name_for("123"), "_123");
    assert_eq!(database_name_for("My-Shop"), "my_shop");
}

fn s3_bucket_ok(name: &str) -> bool {
    let bytes = name.as_bytes();
    (3..=63).contains(&bytes.len())
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'.')
        && bytes[0].is_ascii_alphanumeric()
        && bytes[bytes.len() - 1].is_ascii_alphanumeric()
}

#[test]
fn ordinary_bucket_names_are_valid() {
    for database in ["shop", "my_shop", "_123", "a", "ab", &"a".repeat(63)] {
        let bucket = bucket_name(database);
        assert!(s3_bucket_ok(&bucket), "{database:?} -> {bucket:?}");
    }
}

#[test]
fn bucket_names_start_and_end_with_a_letter_or_digit() {
    // Folders `shop-`, `-`, and `ab_` give these database names.
    for database in [
        database_name_for("shop-"),
        database_name_for("-"),
        database_name_for("ab_"),
    ] {
        let bucket = bucket_name(&database);
        assert!(s3_bucket_ok(&bucket), "{database:?} -> {bucket:?}");
    }
}

// --- custom add-ons and background tasks ---------------------------------------------

use crate::addons::custom::{env_prefix, expand_args, validate as validate_custom};
use crate::addons::valid_id;
use crate::addons::workers::validate as validate_worker;

fn custom_addon(id: &str, port: u16, enabled: bool) -> CustomAddon {
    CustomAddon {
        id: id.to_string(),
        name: id.to_string(),
        command: std::env::current_exe().unwrap().display().to_string(),
        args: Vec::new(),
        port,
        web: false,
        enabled,
    }
}

#[test]
fn ids_at_the_edges() {
    assert!(valid_id("a"));
    assert!(valid_id(&"a".repeat(32)));
    assert!(!valid_id(&"a".repeat(33)));
    assert!(valid_id("a--b"));
    assert!(valid_id("a1"));
    for bad in [
        "", "-", "a-", "-a", "1a", "A", "aB", "a_b", "a.b", "a b", "é", "a/b", "ａ",
    ] {
        assert!(!valid_id(bad), "{bad:?}");
    }
}

#[test]
fn custom_addon_validation_edges() {
    let base = custom_addon("valkey", 6390, true);
    assert!(validate_custom(&base).is_ok());
    for (change, label) in [
        (
            CustomAddon {
                id: "redis".into(),
                ..base.clone()
            },
            "built-in id",
        ),
        (
            CustomAddon {
                id: "Valkey".into(),
                ..base.clone()
            },
            "uppercase id",
        ),
        (
            CustomAddon {
                name: "   ".into(),
                ..base.clone()
            },
            "blank name",
        ),
        (
            CustomAddon {
                name: "a\nb".into(),
                ..base.clone()
            },
            "newline name",
        ),
        (
            CustomAddon {
                name: "a".repeat(41),
                ..base.clone()
            },
            "long name",
        ),
        (
            CustomAddon {
                port: 1023,
                ..base.clone()
            },
            "low port",
        ),
        (
            CustomAddon {
                port: 0,
                ..base.clone()
            },
            "zero port",
        ),
        (
            CustomAddon {
                args: vec!["x".into(); 33],
                ..base.clone()
            },
            "too many args",
        ),
        (
            CustomAddon {
                args: vec!["x".repeat(513)],
                ..base.clone()
            },
            "long arg",
        ),
        (
            CustomAddon {
                command: "valkey-server".into(),
                ..base.clone()
            },
            "relative command",
        ),
        (
            CustomAddon {
                command: String::new(),
                ..base.clone()
            },
            "empty command",
        ),
    ] {
        assert!(validate_custom(&change).is_err(), "{label}");
    }
    // 40 Thai characters are more than 40 bytes but within the limit.
    assert!(validate_custom(&CustomAddon {
        name: "ก".repeat(40),
        ..base.clone()
    })
    .is_ok());
    assert!(validate_custom(&CustomAddon {
        port: 65535,
        ..base.clone()
    })
    .is_ok());
}

#[test]
fn placeholders_expand_every_occurrence_and_never_twice() {
    let mut addon = custom_addon("hub", 7000, true);
    addon.args = vec![
        "--port={port}".into(),
        "{port}{port}".into(),
        "--dir={data_dir}/{port}".into(),
        "{PORT}".into(),
        "{ port }".into(),
        "{data_dir".into(),
        String::new(),
    ];
    // A data folder whose own path contains a placeholder is not expanded again.
    let data_dir = std::path::Path::new("/d/{port}");
    let expanded: Vec<String> = expand_args(&addon, data_dir)
        .into_iter()
        .map(|arg| arg.into_string().unwrap())
        .collect();
    let dir = data_dir.to_string_lossy();
    assert_eq!(
        expanded,
        vec![
            "--port=7000".to_string(),
            "70007000".to_string(),
            format!("--dir={dir}/7000"),
            "{PORT}".to_string(),
            "{ port }".to_string(),
            "{data_dir".to_string(),
            String::new(),
        ]
    );
}

#[test]
fn env_prefixes_are_valid_variable_names() {
    assert_eq!(env_prefix("my-s3"), "CHAMP_MY_S3");
    assert_eq!(env_prefix("a--b"), "CHAMP_A__B");
    assert_eq!(env_prefix("a1"), "CHAMP_A1");
}

fn worker(project: &str, args: &[&str]) -> ProjectWorker {
    ProjectWorker {
        id: "queue".to_string(),
        project: project.to_string(),
        name: "Queue".to_string(),
        args: args.iter().map(|arg| arg.to_string()).collect(),
        enabled: false,
    }
}

#[test]
fn worker_scripts_must_be_plain_relative_paths() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("shop");
    std::fs::create_dir_all(project.join("bin")).unwrap();
    std::fs::write(project.join("artisan"), "<?php").unwrap();
    std::fs::write(project.join("bin/console"), "<?php").unwrap();

    assert!(validate_worker(&worker("shop", &["artisan"]), dir.path()).is_ok());
    // Arguments after the script may look like options.
    assert!(validate_worker(
        &worker("shop", &["artisan", "-v", "--queue=a b"]),
        dir.path()
    )
    .is_ok());
    for args in [
        &["./artisan"][..],
        &["bin/../artisan"][..],
        &["bin"][..],
        &["-d", "artisan"][..],
        &["--", "artisan"][..],
        &[""][..],
        &["artisan\0"][..],
        &["artisan", "a\0b"][..],
        &["C:artisan"][..],
        &["\\\\server\\share\\x.php"][..],
    ] {
        assert!(
            validate_worker(&worker("shop", args), dir.path()).is_err(),
            "{args:?}"
        );
    }
    let too_many: Vec<&str> = std::iter::once("artisan")
        .chain(std::iter::repeat_n("x", 32))
        .collect();
    assert!(validate_worker(&worker("shop", &too_many), dir.path()).is_err());
    let long = "x".repeat(513);
    assert!(validate_worker(&worker("shop", &["artisan", &long]), dir.path()).is_err());
    for project in [
        "",
        ".",
        "..",
        ".hidden",
        "shop/bin",
        "shop\\bin",
        "C:",
        "missing",
    ] {
        assert!(
            validate_worker(&worker(project, &["artisan"]), dir.path()).is_err(),
            "{project:?}"
        );
    }
    let mut blank_name = worker("shop", &["artisan"]);
    blank_name.name = " \t ".to_string();
    assert!(validate_worker(&blank_name, dir.path()).is_err());
}
