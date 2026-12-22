//! `.htaccess` discovery/parsing and Caddyfile-fragment writers.

use super::caddyfile::DATABASE_TOOL_PATHS;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub(super) struct HtaccessCompatibilityRule {
    pub(super) request_prefix: String,
    pub(super) project_prefix: String,
    pub(super) extensionless_php: bool,
    pub(super) front_controller: Option<String>,
    pub(super) error_404: Option<String>,
    pub(super) directory_indexes: Vec<String>,
    pub(super) deny_all: bool,
    pub(super) disable_indexes: bool,
    /// Paths the directory forbids (`<FilesMatch> Require all denied`,
    /// `RewriteRule <re> - [F]`), as regexps over the path below this
    /// directory (no leading `/`). See [`deny_path_regexp`].
    pub(super) deny_patterns: Vec<String>,
    /// Files a whole-directory deny still serves (`Deny from all` plus
    /// `<FilesMatch …> Allow from all` / `Require all granted`), as patterns
    /// like [`Self::deny_patterns`].
    pub(super) allow_patterns: Vec<String>,
    /// The front controller rule's own pattern, kept when its target uses
    /// `$1`-style backreferences so they can be captured.
    pub(super) front_controller_pattern: Option<String>,
    /// `[QSA]`: the target's query is added to the request's, not swapped for it.
    pub(super) front_controller_qsa: bool,
}

/// A scoped section the parser is inside: only a top-level `<Files>` /
/// `<FilesMatch>` is translated (to a deny pattern), anything else is skipped.
enum Section {
    Files(Option<String>),
    Other,
}

pub(super) fn discover_htaccess_rules(projects_dir: &Path) -> Vec<HtaccessCompatibilityRule> {
    let mut files = Vec::new();
    collect_htaccess_files(projects_dir, &mut files);
    files.sort();

    let mut rules: Vec<HtaccessCompatibilityRule> = files
        .iter()
        .filter_map(|path| parse_htaccess_file(projects_dir, path))
        .collect();

    rules.sort_by(|a, b| {
        b.request_prefix
            .len()
            .cmp(&a.request_prefix.len())
            .then_with(|| a.request_prefix.cmp(&b.request_prefix))
    });
    rules
}

/// A cheap fingerprint of what the generated Caddyfile depends on in the
/// projects folder: every `.htaccess` (path, size, modification time) and
/// which project folders serve `public/`. A change means the running web
/// server's rules are stale.
pub(super) fn site_rules_fingerprint(projects_dir: &Path) -> u64 {
    use std::hash::{Hash, Hasher};

    let mut files = Vec::new();
    collect_htaccess_files(projects_dir, &mut files);
    files.sort();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for file in &files {
        file.hash(&mut hasher);
        if let Ok(metadata) = fs::metadata(file) {
            metadata.len().hash(&mut hasher);
            metadata.modified().ok().hash(&mut hasher);
        }
    }
    if let Ok(entries) = fs::read_dir(projects_dir) {
        let mut public_roots: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|folder| super::caddyfile::serves_public(folder))
            .collect();
        public_roots.sort();
        public_roots.hash(&mut hasher);
    }
    hasher.finish()
}

// R-10: Bound the .htaccess scan so it cannot walk forever or waste time.
// `path.is_dir()` follows symlinks, so a symlink cycle could recurse until the
// stack overflows; using the DirEntry's own file type avoids following the
// entry. The one exception is a link directly in the projects folder (a
// project kept elsewhere and linked in): Caddy serves it like any other, so
// its deny rules must count. Links below that are not followed, so the walk
// still ends. A depth cap and a dependency/VCS directory skip-list keep it
// cheap on real projects.
pub(super) const MAX_HTACCESS_DEPTH: usize = 12;

pub(super) const HTACCESS_SKIP_DIRS: [&str; 6] = [
    "node_modules",
    "vendor",
    ".git",
    ".svn",
    ".hg",
    "bower_components",
];

pub(super) fn collect_htaccess_files(dir: &Path, files: &mut Vec<PathBuf>) {
    collect_htaccess_files_inner(dir, files, 0);
}

pub(super) fn collect_htaccess_files_inner(dir: &Path, files: &mut Vec<PathBuf>, depth: usize) {
    if depth > MAX_HTACCESS_DEPTH {
        return;
    }

    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };

        let name = entry.file_name();
        let is_htaccess = name.to_string_lossy().eq_ignore_ascii_case(".htaccess");
        let (is_dir, is_file) = if file_type.is_symlink() {
            let target = fs::metadata(entry.path()).ok();
            (
                depth == 0 && target.as_ref().is_some_and(|meta| meta.is_dir()),
                is_htaccess && target.is_some_and(|meta| meta.is_file()),
            )
        } else {
            (file_type.is_dir(), file_type.is_file())
        };

        if is_dir {
            let skip = HTACCESS_SKIP_DIRS
                .iter()
                .any(|skip| name.to_string_lossy().eq_ignore_ascii_case(skip));
            if skip {
                continue;
            }
            collect_htaccess_files_inner(&entry.path(), files, depth + 1);
        } else if is_file && is_htaccess {
            files.push(entry.path());
        }
    }
}

pub(super) fn parse_htaccess_file(
    projects_dir: &Path,
    path: &Path,
) -> Option<HtaccessCompatibilityRule> {
    let htaccess_dir = path.parent()?;
    let relative_dir = htaccess_dir.strip_prefix(projects_dir).ok()?;
    let request_prefix = request_prefix_from_relative_path(relative_dir);
    let project_prefix = project_prefix_from_relative_path(relative_dir);
    // Lossy: one comment in an old Thai or Latin code page must not drop the
    // whole file, and with it a "Deny from all". The directives are ASCII.
    let bytes = fs::read(path).ok()?;
    let content = String::from_utf8_lossy(&bytes);
    // Editors on Windows may save a UTF-8 byte order mark.
    let content = content.strip_prefix('\u{FEFF}').unwrap_or(&content);

    let mut rule = HtaccessCompatibilityRule {
        request_prefix,
        project_prefix,
        ..Default::default()
    };

    let mut sections: Vec<Section> = Vec::new();
    let mut denies = false;
    let mut allows_exception = false;
    // `Order allow,deny`: a matching Deny wins over every Allow.
    let mut deny_wins = false;
    // Access lines inside the current top-level <Files>/<FilesMatch>.
    let mut section_denies = false;
    let mut section_allows = false;
    // `Require all granted` / `Allow from all` there (an exception to a
    // whole-directory deny; the latter not under `Order allow,deny`).
    let mut section_granted = false;
    let mut section_allows_all = false;
    let mut allowed_from_all = Vec::new();
    // A RewriteCond applies to the next RewriteRule only, and a conditional
    // [F] cannot be expressed as a plain path rule.
    let mut pending_condition = false;
    // `RewriteEngine` is one setting for the whole directory (the last one
    // wins); left unset it is inherited, so rules count unless it is off.
    let mut rewrite_engine_off = false;
    let mut rewrite_denies = Vec::new();

    for raw_line in content.lines() {
        let line = strip_htaccess_comment(raw_line);
        if line.is_empty() {
            continue;
        }

        let lower = line.to_ascii_lowercase();
        if opens_scoped_section(&lower) {
            let section = match files_section_pattern(&line) {
                Some(pattern) if sections.is_empty() => Section::Files(pattern),
                _ => Section::Other,
            };
            if sections.is_empty() {
                section_denies = false;
                section_allows = false;
                section_granted = false;
                section_allows_all = false;
            }
            sections.push(section);
            continue;
        }
        if closes_scoped_section(&lower) {
            if let Some(Section::Files(Some(pattern))) = sections.pop() {
                // "Deny from all" plus "Allow from 127.0.0.1" is local-only,
                // and CHAMP is local-only: only an unconditional deny counts.
                if sections.is_empty() && section_denies && !section_allows {
                    rule.deny_patterns.push(pattern);
                } else if sections.is_empty() && !section_denies {
                    if section_granted {
                        rule.allow_patterns.push(pattern);
                    } else if section_allows_all {
                        allowed_from_all.push(pattern);
                    }
                }
            }
            continue;
        }

        if let Some(section) = sections.last() {
            // Only a top-level <Files>/<FilesMatch> maps to a path rule;
            // <If>, <Limit>, and nested sections apply to some requests only.
            if sections.len() == 1 && matches!(section, Section::Files(_)) {
                if denies_access(&lower) {
                    section_denies = true;
                } else if allows_exception_line(&lower) {
                    section_allows = true;
                }
                section_granted |= tokens_are(&lower, &["require", "all", "granted"]);
                section_allows_all |= tokens_are(&lower, &["allow", "from", "all"]);
            }
            continue;
        }

        if denies_access(&lower) {
            denies = true;
            continue;
        }
        if allows_exception_line(&lower) {
            allows_exception = true;
            continue;
        }
        if lower.starts_with("order") {
            deny_wins = lower
                .split_whitespace()
                .skip(1)
                .collect::<String>()
                .starts_with("allow,deny");
            continue;
        }

        if let Some(state) = lower.strip_prefix("rewriteengine") {
            match state.trim() {
                "off" => rewrite_engine_off = true,
                "on" => rewrite_engine_off = false,
                _ => {}
            }
            continue;
        }

        if lower.starts_with("rewritecond") {
            pending_condition = true;
            continue;
        }

        if lower.starts_with("options") && lower.contains("-indexes") {
            rule.disable_indexes = true;
            continue;
        }

        if lower.starts_with("errordocument") {
            if let Some(target) = parse_error_document_404(&line) {
                rule.error_404 = Some(resolve_htaccess_target(
                    &target,
                    &rule.request_prefix,
                    &rule.project_prefix,
                ));
            }
            continue;
        }

        if lower.starts_with("directoryindex") {
            rule.directory_indexes
                .extend(parse_php_directory_indexes(&line));
            continue;
        }

        if lower.starts_with("rewriterule") {
            let conditional = std::mem::take(&mut pending_condition);
            let Some(parts) = RewriteRuleParts::parse(&line) else {
                continue;
            };
            if parts.forbids() {
                if !conditional {
                    if let Some(pattern) = rewrite_deny_pattern(&parts.pattern) {
                        rewrite_denies.push(pattern);
                    }
                }
                continue;
            }
            let replacement_lower = parts.target.to_ascii_lowercase();
            if is_front_controller_rewrite(&replacement_lower) {
                rule.front_controller = Some(resolve_htaccess_target(
                    &parts.target,
                    &rule.request_prefix,
                    &rule.project_prefix,
                ));
                rule.front_controller_pattern =
                    has_backreference(&parts.target).then(|| parts.pattern.clone());
                rule.front_controller_qsa = parts.has_flag("QSA");
            } else if is_extensionless_php_rewrite(&replacement_lower) {
                rule.extensionless_php = true;
            }
        }
    }

    // "Deny from all" plus "Allow from 127.0.0.1" is a local-only area, and CHAMP
    // is local-only, so only an unconditional deny becomes a 403 rule.
    rule.deny_all = denies && !allows_exception;
    if !deny_wins {
        rule.allow_patterns.extend(allowed_from_all);
    }
    if !rule.deny_all {
        rule.allow_patterns.clear();
    }
    if rewrite_engine_off {
        rule.front_controller = None;
        rule.front_controller_pattern = None;
        rule.front_controller_qsa = false;
        rule.extensionless_php = false;
    } else {
        rule.deny_patterns.extend(rewrite_denies);
    }
    // A pattern Caddy cannot take is dropped rather than breaking the config.
    // (A dropped exception only refuses more.)
    let prefix = rule.request_prefix.clone();
    rule.deny_patterns
        .retain(|pattern| caddy_regexp_usable(&deny_path_regexp(&prefix, pattern)));
    rule.allow_patterns
        .retain(|pattern| caddy_regexp_usable(&deny_path_regexp(&prefix, pattern)));

    if rule.extensionless_php
        || rule.front_controller.is_some()
        || rule.error_404.is_some()
        || !rule.directory_indexes.is_empty()
        || rule.deny_all
        || rule.disable_indexes
        || !rule.deny_patterns.is_empty()
    {
        Some(rule)
    } else {
        None
    }
}

/// Sections whose directives apply to some requests only. `<IfModule>` is not
/// one of them: its content applies to the whole directory on a stock Apache.
const SCOPED_SECTIONS: [&str; 7] = [
    "files",
    "filesmatch",
    "limit",
    "limitexcept",
    "if",
    "elseif",
    "else",
];

fn section_name(lower_line: &str) -> Option<&str> {
    lower_line
        .split(|ch: char| ch.is_whitespace() || ch == '>')
        .next()
}

fn opens_scoped_section(lower_line: &str) -> bool {
    lower_line
        .strip_prefix('<')
        .is_some_and(|rest| section_name(rest).is_some_and(|name| SCOPED_SECTIONS.contains(&name)))
}

fn closes_scoped_section(lower_line: &str) -> bool {
    lower_line
        .strip_prefix("</")
        .is_some_and(|rest| section_name(rest).is_some_and(|name| SCOPED_SECTIONS.contains(&name)))
}

/// Whether the line's directive and arguments are exactly `tokens`.
fn tokens_are(lower_line: &str, tokens: &[&str]) -> bool {
    lower_line.split_whitespace().eq(tokens.iter().copied())
}

/// `Deny from all` / `Require all denied`, as whole words: `Deny from
/// allegro.pl` refuses one host only.
fn denies_access(lower_line: &str) -> bool {
    let mut tokens = lower_line.split_whitespace();
    (tokens.next() == Some("deny") && tokens.next() == Some("from") && tokens.any(|t| t == "all"))
        || tokens_are(lower_line, &["require", "all", "denied"])
}

fn allows_exception_line(lower_line: &str) -> bool {
    lower_line.starts_with("allow from") || lower_line.starts_with("require ip")
}

/// For a `<Files …>` / `<FilesMatch …>` opening line, the deny pattern (over
/// the path below the directory) its access lines would protect: `Some(None)`
/// when it is such a section but the name cannot be translated, `None` when
/// the line opens another kind of section.
fn files_section_pattern(line: &str) -> Option<Option<String>> {
    let inner = line.trim().strip_prefix('<')?.trim_end_matches('>').trim();
    let (name, argument) = inner
        .split_once(char::is_whitespace)
        .map(|(name, rest)| (name, rest.trim()))
        .unwrap_or((inner, ""));
    let unquote = |value: &str| value.trim().trim_matches(['"', '\'']).to_string();
    let file_name_regexp = if name.eq_ignore_ascii_case("filesmatch") {
        unquote(argument)
    } else if name.eq_ignore_ascii_case("files") {
        match argument.strip_prefix('~') {
            // `<Files ~ "re">` is the old spelling of <FilesMatch>.
            Some(regexp) => unquote(regexp),
            None => format!("^{}$", glob_to_regexp(&unquote(argument))),
        }
    } else {
        return None;
    };
    Some((!file_name_regexp.is_empty()).then(|| file_name_deny_pattern(&file_name_regexp)))
}

/// Apache `<Files>` wildcards (`*`, `?`) within one path segment.
fn glob_to_regexp(glob: &str) -> String {
    let mut out = String::new();
    for ch in glob.chars() {
        match ch {
            '*' => out.push_str("[^/]*"),
            '?' => out.push_str("[^/]"),
            other => out.push_str(&regex::escape(&other.to_string())),
        }
    }
    out
}

/// A file-name regexp (matched against the last path segment, in any
/// sub-folder) as a pattern over the path below the directory. Each top-level
/// alternative keeps its own `^`, and the match stays inside the last segment
/// (see [`confine_to_file_name`]).
fn file_name_deny_pattern(file_name_regexp: &str) -> String {
    let alternatives: Vec<String> = top_level_alternatives(file_name_regexp)
        .into_iter()
        .map(|alternative| match alternative.strip_prefix('^') {
            Some(anchored) => format!("(?:{})", confine_to_file_name(anchored)),
            None => format!("[^/]*?(?:{})", confine_to_file_name(alternative)),
        })
        .collect();
    format!("(?:.*/)?(?:{})[^/]*$", alternatives.join("|"))
}

/// A `RewriteRule` pattern (per-directory: matched against the path below the
/// directory, no leading `/`) as a deny pattern. Negated patterns are skipped.
fn rewrite_deny_pattern(pattern: &str) -> Option<String> {
    if pattern.starts_with('!') {
        return None;
    }
    Some(format!("(?:{})", per_directory_regexp(pattern)))
}

/// A per-directory `RewriteRule` pattern (Apache searches it anywhere in the
/// path below the directory) as a regexp anchored at the start of that path.
/// Each top-level alternative keeps its own `^`: in `^private/|\.bak$` only
/// the first one is anchored.
fn per_directory_regexp(pattern: &str) -> String {
    let relative = |alternative: &str| match alternative.strip_prefix('^') {
        Some(anchored) => anchored.to_string(),
        None => format!(".*?(?:{alternative})"),
    };
    match top_level_alternatives(pattern).as_slice() {
        [single] => relative(single),
        alternatives => format!(
            "(?:{})",
            alternatives
                .iter()
                .map(|alternative| format!("(?:{})", relative(alternative)))
                .collect::<Vec<_>>()
                .join("|")
        ),
    }
}

/// The length of the character class `class` starts with (`[` … `]`,
/// POSIX `[:name:]` items and escapes included); the rest of the text when
/// it is not closed (such a regexp does not compile anyway).
fn class_len(class: &str) -> usize {
    let mut index = 1;
    if class[index..].starts_with('^') {
        index += 1;
    }
    if class[index..].starts_with(']') {
        index += 1; // a leading `]` is literal
    }
    while let Some(ch) = class[index..].chars().next() {
        let rest = &class[index..];
        if ch == '\\' {
            index += 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
        } else if let Some(end) = rest.starts_with("[:").then(|| rest.find(":]")).flatten() {
            index += end + 2;
        } else if ch == ']' {
            return index + 1;
        } else {
            index += ch.len_utf8();
        }
    }
    class.len()
}

/// The length of the regexp item `rest` starts with: an escape, a class, or
/// one character.
fn item_len(rest: &str) -> usize {
    match rest.chars().next() {
        Some('\\') => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
        Some('[') => class_len(rest),
        Some(ch) => ch.len_utf8(),
        None => 0,
    }
}

/// `regexp` split at its top-level `|` (outside groups, classes, escapes).
fn top_level_alternatives(regexp: &str) -> Vec<&str> {
    let mut alternatives = Vec::new();
    let (mut depth, mut start, mut index) = (0usize, 0, 0);
    while index < regexp.len() {
        let rest = &regexp[index..];
        match rest.as_bytes()[0] {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b'|' if depth == 0 => {
                alternatives.push(&regexp[start..index]);
                start = index + 1;
            }
            _ => {}
        }
        index += item_len(rest);
    }
    alternatives.push(&regexp[start..]);
    alternatives
}

/// A class that matches nothing: Rust and Go both take it.
const NEVER_MATCHES: &str = r"[^\s\S]";

/// A file-name regexp that cannot match across a `/`: Apache tests the file
/// name only, while Caddy matches the whole path. `.`, negated classes and
/// `\D`/`\W`/`\S` leave out `/`, and a literal `/` (never in a file name)
/// matches nothing. A positive class that lists `/` is kept as written.
fn confine_to_file_name(regexp: &str) -> String {
    let mut out = String::new();
    let mut index = 0;
    while index < regexp.len() {
        let rest = &regexp[index..];
        let len = item_len(rest);
        let item = &rest[..len];
        match item {
            "." => out.push_str("[^/]"),
            "/" | "\\/" => out.push_str(NEVER_MATCHES),
            "\\D" => out.push_str(r"[^\d/]"),
            "\\W" => out.push_str(r"[^\w/]"),
            "\\S" => out.push_str(r"[^\s/]"),
            class if class.starts_with("[^") && class.ends_with(']') && !class.contains('/') => {
                out.push_str(&class[..class.len() - 1]);
                out.push_str("/]");
            }
            other => out.push_str(other),
        }
        index += len;
    }
    out
}

/// `literal` as a regexp that Caddy can take: braces, which a Caddyfile
/// token would read as a placeholder, are written as `\x7B` / `\x7D`.
pub(super) fn literal_regexp(literal: &str) -> String {
    regex::escape(literal)
        .replace("\\{", "\\x7B")
        .replace("\\}", "\\x7D")
}

/// The full `path_regexp` for a deny pattern under `prefix` (a URL path such
/// as `/site/user`). Case-insensitive: on a case-insensitive file system
/// (Windows, default macOS) `/BACKUP.SQL` reaches the same file.
pub(super) fn deny_path_regexp(prefix: &str, pattern: &str) -> String {
    format!(
        "(?i)^{}/{}",
        literal_regexp(prefix.trim_end_matches('/')),
        pattern
    )
}

/// Whether Caddy can take `regexp` as a matcher token: no braces, which a
/// Caddyfile reads as placeholders (`{2,3}` counts included), and syntax that
/// Rust's regex and Go's RE2 (Caddy) both read the same way. A pattern Caddy
/// refuses stops the web server for every project, so anything else is out.
pub(super) fn caddy_regexp_usable(regexp: &str) -> bool {
    !regexp.contains(['{', '}']) && go_reads_like_rust(regexp) && regex::Regex::new(regexp).is_ok()
}

/// Escaped letters both engines read the same (`\pL`: a one-letter class).
/// Others are Rust-only (`\<`, `\>` word boundaries) or Go-only (`\Q…\E`, octal).
const PORTABLE_ESCAPES: &str = "dDsSwWbBAztnrfvaxpP";

/// An allow-list check for syntax Rust's regex accepts but Go rejects or
/// reads differently: a repetition of a repetition (PCRE possessive `a++`,
/// `a*+`; only one lazy `?` may follow), flags other than `imsU` (`(?x)`,
/// `(?u)`, `(?R)`), escapes outside [`PORTABLE_ESCAPES`] and punctuation, and
/// nested classes or class set operations (`[a[b]]`, `&&`, `--`, `~~`).
fn go_reads_like_rust(regexp: &str) -> bool {
    #[derive(PartialEq)]
    enum Previous {
        Other,
        Repeat,
        Lazy,
    }
    let portable_escape = |escaped: char| {
        if escaped.is_ascii_alphanumeric() {
            PORTABLE_ESCAPES.contains(escaped)
        } else {
            escaped.is_ascii_punctuation() && !matches!(escaped, '<' | '>')
        }
    };
    let mut previous = Previous::Other;
    let mut index = 0;
    while index < regexp.len() {
        let rest = &regexp[index..];
        let len = item_len(rest);
        let item = &rest[..len];
        if let Some(escaped) = item.strip_prefix('\\') {
            if !escaped.chars().next().is_some_and(portable_escape) {
                return false;
            }
        } else if item.starts_with('[') {
            if !class_is_portable(item, portable_escape) {
                return false;
            }
        } else if let Some(group) = rest.strip_prefix("(?") {
            let Some(prefix_len) = group_prefix_len(group) else {
                return false;
            };
            index += 2 + prefix_len;
            previous = Previous::Other;
            continue;
        }
        previous = match (item, previous) {
            ("?", Previous::Repeat) => Previous::Lazy,
            ("*" | "+" | "?", Previous::Repeat | Previous::Lazy) => return false,
            ("*" | "+" | "?", _) => Previous::Repeat,
            _ => Previous::Other,
        };
        index += len;
    }
    true
}

/// Whether a class reads the same in both engines (see [`go_reads_like_rust`]).
fn class_is_portable(class: &str, portable_escape: impl Fn(char) -> bool) -> bool {
    let mut index = 1;
    let mut previous = '[';
    while let Some(ch) = class[index..].chars().next() {
        let rest = &class[index..];
        if ch == '\\' {
            match rest[1..].chars().next() {
                Some(escaped) if portable_escape(escaped) => index += 1 + escaped.len_utf8(),
                _ => return false,
            }
            previous = 'x';
            continue;
        }
        if let Some(end) = rest.starts_with("[:").then(|| rest.find(":]")).flatten() {
            index += end + 2;
            previous = 'x';
            continue;
        }
        if ch == '[' || (matches!(ch, '&' | '-' | '~') && previous == ch) {
            return false;
        }
        previous = ch;
        index += ch.len_utf8();
    }
    true
}

/// After `(?`: the length of a group's prefix both engines read alike, a
/// named group (`P<name>` / `<name>`) or flags from `imsU-` ending in `:` or
/// `)`; `None` for anything else (look-around, `(?x)`, ...).
fn group_prefix_len(group: &str) -> Option<usize> {
    if let Some(name) = group.strip_prefix("P<").or_else(|| group.strip_prefix('<')) {
        let end = name.find('>')?;
        let valid = end > 0
            && name[..end]
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
        return valid.then_some(group.len() - name.len() + end + 1);
    }
    let end = group.find([':', ')'])?;
    group[..end]
        .chars()
        .all(|flag| matches!(flag, 'i' | 'm' | 's' | 'U' | '-'))
        .then_some(end + 1)
}

fn has_backreference(target: &str) -> bool {
    target
        .as_bytes()
        .windows(2)
        .any(|pair| pair[0] == b'$' && pair[1].is_ascii_digit())
}

struct RewriteRuleParts {
    pattern: String,
    target: String,
    flags: Vec<String>,
}

impl RewriteRuleParts {
    fn parse(line: &str) -> Option<Self> {
        let unquote = |value: &str| value.trim_matches(['"', '\'']).to_string();
        let mut tokens = line.split_whitespace().skip(1);
        let pattern = unquote(tokens.next()?);
        let target = unquote(tokens.next()?);
        let flags = tokens
            .next()
            .map(|flags| {
                flags
                    .trim_matches(['[', ']'])
                    .split(',')
                    .map(|flag| flag.trim().to_ascii_uppercase())
                    .collect()
            })
            .unwrap_or_default();
        (!pattern.is_empty() && !target.is_empty()).then_some(Self {
            pattern,
            target,
            flags,
        })
    }

    fn has_flag(&self, name: &str) -> bool {
        self.flags.iter().any(|flag| flag == name)
    }

    /// `[F]` (403), `[G]` (410), or `[R=4xx]`: Apache refuses the request
    /// (with a status outside 300-399, `R` drops the substitution and stops).
    fn forbids(&self) -> bool {
        self.has_flag("F")
            || self.has_flag("FORBIDDEN")
            || self.has_flag("G")
            || self.has_flag("GONE")
            || self.flags.iter().any(|flag| {
                flag.split_once('=')
                    .filter(|(name, _)| matches!(*name, "R" | "REDIRECT"))
                    .and_then(|(_, status)| status.trim().parse::<u16>().ok())
                    .is_some_and(|status| (400..500).contains(&status))
            })
    }
}

/// The front controller target for a rule, plus the `path_regexp` matcher
/// line it needs: `$N` becomes the capture `{re.<capture>.N}` of the rule's
/// own pattern under `prefix`, and `[QSA]` keeps the request's query.
/// Without a usable pattern the target is used as written.
pub(super) fn front_controller_rewrite(
    rule: &HtaccessCompatibilityRule,
    target: &str,
    prefix: &str,
    capture: &str,
) -> (Option<String>, String) {
    let mut target = target.to_string();
    let mut matcher_line = None;
    if let Some(pattern) = &rule.front_controller_pattern {
        let regexp = format!(
            "^{}/{}",
            literal_regexp(prefix.trim_end_matches('/')),
            per_directory_regexp(pattern)
        );
        if caddy_regexp_usable(&regexp) {
            matcher_line = Some(format!(
                "        path_regexp {capture} {}\n",
                caddy_token(&regexp)
            ));
            for digit in 0..=9 {
                target = target.replace(&format!("${digit}"), &format!("{{re.{capture}.{digit}}}"));
            }
        }
    }
    if rule.front_controller_qsa && target.contains('?') {
        target.push_str("&{query}");
    }
    (matcher_line, target)
}

/// `.htaccess` deny patterns as `handle … { respond 403 }` blocks. `host`
/// limits them to one project domain; `prefix` is the URL path of the
/// `.htaccess` directory on that site.
pub(super) fn append_deny_pattern_rules(
    content: &mut String,
    rule: &HtaccessCompatibilityRule,
    matcher_base: &str,
    host: Option<&str>,
    prefix: &str,
) {
    for (index, pattern) in rule.deny_patterns.iter().enumerate() {
        let matcher = format!("{matcher_base}_{index}");
        content.push_str(&format!("    @{matcher} {{\n"));
        if let Some(host) = host {
            content.push_str(&format!("        host {host}\n"));
        }
        content.push_str(&format!(
            "        path_regexp {}\n",
            caddy_token(&deny_path_regexp(prefix, pattern))
        ));
        if prefix == "/" && host.is_none() {
            content.push_str(&format!("        not path {}\n", DATABASE_TOOL_PATHS));
        }
        content.push_str("    }\n");
        content.push_str(&format!("    handle @{matcher} {{\n"));
        content.push_str("        respond 403\n");
        content.push_str("    }\n\n");
    }
}

/// The line without surrounding whitespace, or `""` for a comment. Apache
/// comments are whole lines starting with `#`; a `#` after a directive is
/// part of it (`<FilesMatch "^#.*#$">`), not a comment.
pub(super) fn strip_htaccess_comment(line: &str) -> String {
    let line = line.trim();
    if line.starts_with('#') {
        String::new()
    } else {
        line.to_string()
    }
}

pub(super) fn request_prefix_from_relative_path(relative_dir: &Path) -> String {
    let parts: Vec<String> = relative_dir
        .components()
        // A component never holds a separator; on Unix `\` is an ordinary
        // name character and must stay part of the folder name.
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .filter(|part| !part.is_empty())
        .collect();

    if parts.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", parts.join("/"))
    }
}

pub(super) fn project_prefix_from_relative_path(relative_dir: &Path) -> String {
    relative_dir
        .components()
        .next()
        .map(|component| format!("/{}", component.as_os_str().to_string_lossy()))
        .unwrap_or_else(|| "/".to_string())
}

pub(super) fn is_extensionless_php_rewrite(replacement: &str) -> bool {
    replacement.contains("$1.php")
        || replacement.contains("${1}.php")
        || replacement.ends_with(".php")
}

pub(super) fn is_front_controller_rewrite(replacement: &str) -> bool {
    let replacement = replacement.trim_start_matches('/');
    replacement == "index.php"
        || replacement.starts_with("index.php?")
        || replacement.ends_with("/index.php")
        || replacement.contains("/index.php?")
}

pub(super) fn parse_error_document_404(line: &str) -> Option<String> {
    let mut parts = line.split_whitespace();
    let directive = parts.next()?;
    if !directive.eq_ignore_ascii_case("errordocument") {
        return None;
    }

    let status = parts.next()?;
    if status != "404" {
        return None;
    }

    let mut target = parts.collect::<Vec<&str>>().join(" ");
    if target.starts_with("/ ") {
        target = format!("/{}", target.trim_start_matches("/ ").trim_start());
    }

    target = target.trim_matches(['"', '\'']).trim().to_string();
    // `ErrorDocument 404 "Page not found"` is a message, not a file; mapping it
    // to a path made every 404 look for a file with that name.
    let is_message =
        !target.starts_with('/') && (target.contains(char::is_whitespace) || !target.contains('.'));
    if is_message || target.starts_with("http://") || target.starts_with("https://") {
        None
    } else {
        Some(target)
    }
}

pub(super) fn parse_php_directory_indexes(line: &str) -> Vec<String> {
    line.split_whitespace()
        .skip(1)
        .map(|value| value.trim_matches(['"', '\'']).replace('\\', "/"))
        .filter(|value| value.to_ascii_lowercase().ends_with(".php"))
        .collect()
}

pub(super) fn resolve_htaccess_target(
    target: &str,
    request_prefix: &str,
    project_prefix: &str,
) -> String {
    let normalized = target.replace('\\', "/");
    if normalized.starts_with('/') {
        let trimmed_project_prefix = trim_slash(project_prefix);
        if project_prefix == "/"
            || normalized == trimmed_project_prefix
            || normalized.starts_with(&format!("{}/", trimmed_project_prefix))
        {
            normalized
        } else {
            join_url_path(project_prefix, normalized.trim_start_matches('/'))
        }
    } else {
        join_url_path(request_prefix, &normalized)
    }
}

pub(super) fn trim_slash(value: &str) -> &str {
    value.trim_end_matches('/')
}

pub(super) fn join_url_path(prefix: &str, suffix: &str) -> String {
    let suffix = suffix.trim_start_matches('/');
    if prefix == "/" {
        format!("/{}", suffix)
    } else if suffix.is_empty() {
        prefix.to_string()
    } else {
        format!("{}/{}", prefix.trim_end_matches('/'), suffix)
    }
}

/// Whether a Caddy `path` pattern would misread `prefix`: `{…}` is a
/// placeholder, `%` makes it compare escape sequences, `*` is a wildcard.
fn needs_path_regexp(prefix: &str) -> bool {
    prefix.contains(['{', '}', '%', '*'])
}

/// A `path_regexp` line matching the request paths `regexp_suffix` allows
/// right after `prefix` (case-insensitive, like `path`).
fn prefix_regexp_line(prefix: &str, regexp_suffix: &str) -> String {
    format!(
        "        path_regexp {}\n",
        caddy_token(&format!(
            "(?i)^{}{regexp_suffix}",
            literal_regexp(prefix.trim_end_matches('/'))
        ))
    )
}

/// The matcher line for `prefix` and everything below it (`None` for `/`).
pub(super) fn caddy_path_matcher_line(prefix: &str) -> Option<String> {
    if prefix == "/" {
        None
    } else if needs_path_regexp(prefix) {
        Some(prefix_regexp_line(prefix, "(?:/|$)"))
    } else {
        Some(format!(
            "        path {} {}\n",
            caddy_token(prefix),
            caddy_token(&format!("{}/*", prefix.trim_end_matches('/')))
        ))
    }
}

/// `value` as one Caddyfile token, quoted only when bare it would read as
/// something else (checked against Caddy 2.11's lexer): whitespace splits it,
/// a leading `#` starts a comment, `<<` a heredoc, `"` or `` ` `` a quoted
/// token, a lone `{` or `}` opens or closes a block, and a trailing `\`
/// escapes the line break.
///
/// Inside double quotes only `\"` is an escape and every other backslash is
/// literal, so backslashes are never doubled. A value that ends in `\` or
/// holds `\"` cannot be written there and goes in backticks, which are fully
/// literal. URL paths never hold both a backtick and such a backslash; for a
/// hand-edited `.htaccess` that does, the double-quoted form is the best left.
pub(super) fn caddy_token(value: &str) -> String {
    let ends_with_backslash = value.ends_with('\\');
    let bare = !value.is_empty()
        && !value.chars().any(char::is_whitespace)
        && !value.starts_with(['#', '"', '`'])
        && !value.starts_with("<<")
        && value != "{"
        && value != "}"
        && !ends_with_backslash;
    if bare {
        value.to_string()
    } else if (ends_with_backslash || value.contains("\\\"")) && !value.contains('`') {
        format!("`{value}`")
    } else {
        format!("\"{}\"", value.replace('"', "\\\""))
    }
}

pub(super) fn caddy_matcher_name(prefix: &str, index: usize, suffix: &str) -> String {
    let mut sanitized = String::new();
    for character in prefix.chars() {
        if character.is_ascii_alphanumeric() {
            sanitized.push(character);
        } else if !sanitized.ends_with('_') {
            sanitized.push('_');
        }
    }
    let sanitized = sanitized.trim_matches('_');
    if sanitized.is_empty() {
        format!("htaccess{}_{}", suffix, index)
    } else {
        format!("htaccess{}_{}_{}", suffix, index, sanitized)
    }
}

/// The files a whole-directory deny under `prefix` still serves
/// (`<FilesMatch …> Allow from all`), as a `not path_regexp` line.
pub(super) fn allow_exception_line(
    rule: &HtaccessCompatibilityRule,
    prefix: &str,
) -> Option<String> {
    (!rule.allow_patterns.is_empty()).then(|| {
        let allowed = format!("(?:{})", rule.allow_patterns.join("|"));
        format!(
            "        not path_regexp {}\n",
            caddy_token(&deny_path_regexp(prefix, &allowed))
        )
    })
}

/// A front controller matcher's prefix and capture lines. A matcher takes one
/// `path_regexp`, and the capture regexp already starts with the prefix, so a
/// prefix written as a regexp (see [`caddy_path_matcher_line`]) is left out.
pub(super) fn push_prefix_and_capture(
    content: &mut String,
    path_line: Option<String>,
    capture_line: Option<String>,
) {
    match (path_line, capture_line) {
        (Some(path_line), Some(capture)) if path_line.trim_start().starts_with("path_regexp") => {
            content.push_str(&capture)
        }
        (path_line, capture) => {
            content.extend(path_line);
            content.extend(capture);
        }
    }
}

/// A directory an `.htaccess` closes off must refuse PHP as well as static files.
/// `respond` sorts after `handle` in Caddy, so a deny written with it would let
/// every `handle` rule below execute the script first. (Rules are already sorted
/// longest prefix first.)
pub(super) fn append_htaccess_deny_rules(
    content: &mut String,
    rules: &[HtaccessCompatibilityRule],
) {
    for (index, rule) in rules.iter().enumerate().filter(|(_, rule)| rule.deny_all) {
        let matcher = caddy_matcher_name(&rule.request_prefix, index, "Deny");
        content.push_str("    # Apache .htaccess compatibility: Deny from all\n");
        content.push_str(&format!("    @{} {{\n", matcher));
        match caddy_path_matcher_line(&rule.request_prefix) {
            Some(path_line) => content.push_str(&path_line),
            None => {
                // A deny at the projects root must not lock out the database tools.
                content.push_str("        path /*\n");
                content.push_str(&format!("        not path {}\n", DATABASE_TOOL_PATHS));
            }
        }
        if let Some(allowed) = allow_exception_line(rule, &rule.request_prefix) {
            content.push_str(&allowed);
        }
        content.push_str("    }\n");
        content.push_str(&format!("    handle @{} {{\n", matcher));
        content.push_str("        respond 403\n");
        content.push_str("    }\n\n");
    }
    for (index, rule) in rules.iter().enumerate() {
        if rule.deny_patterns.is_empty() {
            continue;
        }
        content.push_str("    # Apache .htaccess compatibility: files the directory forbids\n");
        let matcher = caddy_matcher_name(&rule.request_prefix, index, "DenyMatch");
        append_deny_pattern_rules(content, rule, &matcher, None, &rule.request_prefix);
    }
}

pub(super) fn append_htaccess_route_rules(
    content: &mut String,
    rules: &[HtaccessCompatibilityRule],
    php_port: u16,
) {
    if rules.is_empty() {
        return;
    }

    content.push_str("    # Apache .htaccess compatibility: project-specific rewrites\n");
    for (index, rule) in rules.iter().enumerate() {
        if rule.extensionless_php {
            let matcher = caddy_matcher_name(&rule.request_prefix, index, "ExtPhp");
            content.push_str(&format!("    @{} {{\n", matcher));
            if let Some(path_line) = caddy_path_matcher_line(&rule.request_prefix) {
                content.push_str(&path_line);
            }
            content.push_str("        not path */ *.php\n");
            content.push_str("        file {\n");
            content.push_str("            try_files {path}.php\n");
            content.push_str("        }\n");
            content.push_str("    }\n");
            content.push_str(&format!("    handle @{} {{\n", matcher));
            content.push_str("        rewrite * {file_match.relative}\n");
            content.push_str(&format!("        php_fastcgi 127.0.0.1:{}\n", php_port));
            content.push_str("    }\n");
            content.push('\n');
        }

        if !rule.directory_indexes.is_empty() {
            let matcher = caddy_matcher_name(&rule.request_prefix, index, "Index");
            content.push_str(&format!("    @{} {{\n", matcher));
            if rule.request_prefix == "/" {
                content.push_str("        path */\n");
            } else if needs_path_regexp(&rule.request_prefix) {
                content.push_str(&prefix_regexp_line(&rule.request_prefix, "/(?:.*/)?$"));
            } else {
                let prefix = rule.request_prefix.trim_end_matches('/');
                content.push_str(&format!(
                    "        path {} {}\n",
                    caddy_token(&format!("{}/", prefix)),
                    caddy_token(&format!("{}/*/", prefix))
                ));
            }
            content.push_str("        file {\n");
            content.push_str("            try_files");
            for index_file in &rule.directory_indexes {
                content.push_str(&format!(" {{path}}/{}", index_file));
                content.push_str(&format!(" {{path}}{}", index_file));
            }
            content.push('\n');
            content.push_str("        }\n");
            content.push_str("    }\n");
            content.push_str(&format!("    handle @{} {{\n", matcher));
            content.push_str("        rewrite * {file_match.relative}\n");
            content.push_str(&format!("        php_fastcgi 127.0.0.1:{}\n", php_port));
            content.push_str("    }\n");
            content.push('\n');
        }

        if let Some(front_controller) = &rule.front_controller {
            let matcher = caddy_matcher_name(&rule.request_prefix, index, "Front");
            let (capture_line, target) =
                front_controller_rewrite(rule, front_controller, &rule.request_prefix, &matcher);
            content.push_str(&format!("    @{} {{\n", matcher));
            push_prefix_and_capture(
                content,
                caddy_path_matcher_line(&rule.request_prefix),
                capture_line,
            );
            content.push_str("        not path */ *.php\n");
            content.push_str("        not file {\n");
            content.push_str("            try_files {path} {path}/\n");
            content.push_str("        }\n");
            content.push_str("    }\n");
            content.push_str(&format!("    handle @{} {{\n", matcher));
            content.push_str(&format!("        rewrite * {}\n", caddy_token(&target)));
            content.push_str(&format!("        php_fastcgi 127.0.0.1:{}\n", php_port));
            content.push_str("    }\n");
            content.push('\n');
        }
    }
}

pub(super) fn append_htaccess_error_rules(
    content: &mut String,
    rules: &[HtaccessCompatibilityRule],
    php_port: u16,
) {
    let error_rules: Vec<&HtaccessCompatibilityRule> = rules
        .iter()
        .filter(|rule| rule.error_404.is_some())
        .collect();
    if error_rules.is_empty() {
        return;
    }

    content.push_str("    # Apache .htaccess compatibility: ErrorDocument mappings\n");
    content.push_str("    handle_errors {\n");
    for (index, rule) in error_rules.iter().enumerate() {
        let matcher = caddy_matcher_name(&rule.request_prefix, index, "Error404");
        content.push_str(&format!("        @{} {{\n", matcher));
        content.push_str("            expression {err.status_code} == 404\n");
        if let Some(path_line) = caddy_path_matcher_line(&rule.request_prefix) {
            content.push_str(&path_line.replace("        path", "            path"));
        }
        content.push_str("        }\n");
        content.push_str(&format!("        handle @{} {{\n", matcher));
        let error_404 = rule.error_404.as_ref().expect("filtered error_404 rule");
        content.push_str(&format!(
            "            rewrite * {}\n",
            caddy_token(error_404)
        ));
        if error_404.to_ascii_lowercase().ends_with(".php") {
            content.push_str(&format!("            php_fastcgi 127.0.0.1:{}\n", php_port));
        } else {
            content.push_str("            file_server\n");
        }
        content.push_str("        }\n");
    }
    content.push_str("        respond \"{err.status_code} {err.status_text}\" {err.status_code}\n");
    content.push_str("    }\n");
    content.push('\n');
}

pub(super) fn append_htaccess_no_browse_rules(
    content: &mut String,
    rules: &[HtaccessCompatibilityRule],
) {
    let no_browse_rules: Vec<&HtaccessCompatibilityRule> =
        rules.iter().filter(|rule| rule.disable_indexes).collect();
    if no_browse_rules.is_empty() {
        return;
    }

    content.push_str("    # Apache .htaccess compatibility: Options -Indexes\n");
    for (index, rule) in no_browse_rules.iter().enumerate() {
        let matcher = caddy_matcher_name(&rule.request_prefix, index, "NoBrowse");
        content.push_str(&format!("    @{} {{\n", matcher));
        if rule.request_prefix == "/" {
            content.push_str("        path */\n");
        } else if needs_path_regexp(&rule.request_prefix) {
            content.push_str(&prefix_regexp_line(&rule.request_prefix, "(?:/(?:.*/)?)?$"));
        } else {
            let prefix = rule.request_prefix.trim_end_matches('/');
            content.push_str(&format!(
                "        path {} {} {}\n",
                caddy_token(prefix),
                caddy_token(&format!("{}/", prefix)),
                caddy_token(&format!("{}/*/", prefix))
            ));
        }
        // `Options -Indexes` forbids listings only. A directory with an index
        // page has nothing to list, so `file_server` must still serve that page.
        content.push_str("        not file {\n");
        content.push_str(
            "            try_files {path}/index.html {path}index.html {path}/index.htm {path}index.htm\n",
        );
        content.push_str("        }\n");
        content.push_str("    }\n");
        content.push_str(&format!("    respond @{} 403\n", matcher));
        content.push('\n');
    }
}

#[cfg(test)]
mod caddy_token_tests {
    use super::caddy_token;

    #[test]
    fn plain_paths_stay_bare() {
        for value in ["/index.php", "/a\"b", "/a\\b", "/a\\\"b", "/a{b", "/{path}"] {
            assert_eq!(caddy_token(value), value);
        }
    }

    #[test]
    fn tokens_caddy_would_misread_are_quoted() {
        // Expected forms are the ones `caddy adapt` 2.11 reads back as `value`.
        for (value, expected) in [
            ("/a b", "\"/a b\""),
            ("/a\\b c", "\"/a\\b c\""),
            ("/a\"b c", "\"/a\\\"b c\""),
            ("#x", "\"#x\""),
            ("<<x", "\"<<x\""),
            ("\"x", "\"\\\"x\""),
            ("}", "\"}\""),
            ("{", "\"{\""),
            ("", "\"\""),
            ("/end\\", "`/end\\`"),
            ("/a\\\"b c", "`/a\\\"b c`"),
        ] {
            assert_eq!(caddy_token(value), expected, "{value:?}");
        }
    }
}

#[cfg(test)]
mod deny_pattern_tests {
    use super::*;

    fn rule_for(htaccess: &str) -> HtaccessCompatibilityRule {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("site");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(".htaccess"), htaccess).unwrap();
        parse_htaccess_file(temp.path(), &dir.join(".htaccess")).expect("a rule")
    }

    fn denies(rule: &HtaccessCompatibilityRule, path: &str) -> bool {
        rule.deny_patterns.iter().any(|pattern| {
            regex::Regex::new(&deny_path_regexp(&rule.request_prefix, pattern))
                .unwrap()
                .is_match(path)
        })
    }

    #[test]
    fn files_match_deny_protects_matching_files_only() {
        let rule =
            rule_for("<FilesMatch \"\\.(sql|log|bak)$\">\n    Require all denied\n</FilesMatch>\n");
        assert!(denies(&rule, "/site/backup.sql"));
        assert!(denies(&rule, "/site/db/dump.SQL"));
        assert!(!denies(&rule, "/site/index.php"));
        assert!(!denies(&rule, "/other/backup.sql"));
        assert!(!rule.deny_all);
    }

    #[test]
    fn files_glob_and_old_access_syntax_are_translated() {
        let rule = rule_for("<Files \"*.ini\">\nOrder allow,deny\nDeny from all\n</Files>\n");
        assert!(denies(&rule, "/site/config.ini"));
        assert!(denies(&rule, "/site/conf/app.ini"));
        assert!(!denies(&rule, "/site/config.ini.php"));
    }

    #[test]
    fn a_local_only_exception_is_not_a_deny() {
        let rule = rule_for(
            "<Files status.php>\nDeny from all\nAllow from 127.0.0.1\n</Files>\nOptions -Indexes\n",
        );
        assert!(rule.deny_patterns.is_empty());
    }

    #[test]
    fn forbidden_rewrite_rules_become_deny_patterns() {
        // Grav's stock .htaccess.
        let rule = rule_for(
            "RewriteEngine On\nRewriteRule ^(user)/(.*)\\.(txt|md|yaml|yml|php|twig|sh|bat)$ error [F]\n",
        );
        assert!(denies(&rule, "/site/user/accounts/admin.yaml"));
        assert!(!denies(&rule, "/site/user/pages/image.png"));
        assert!(!denies(&rule, "/site/theme/user/x.yaml"));
    }

    #[test]
    fn a_conditional_forbidden_rule_is_not_translated() {
        let rule = rule_for(
            "RewriteCond %{HTTP_USER_AGENT} bot\nRewriteRule .* - [F]\nOptions -Indexes\n",
        );
        assert!(rule.deny_patterns.is_empty());
    }

    #[test]
    fn patterns_caddy_cannot_read_are_dropped() {
        let rule = rule_for(
            "<FilesMatch \"^x{2}$\">\nRequire all denied\n</FilesMatch>\nRewriteRule ^(?!keep) - [F]\nOptions -Indexes\n",
        );
        assert!(rule.deny_patterns.is_empty());
    }

    #[test]
    fn front_controller_backreferences_and_qsa_are_captured() {
        let rule = rule_for(
            "RewriteCond %{REQUEST_FILENAME} !-f\nRewriteRule ^(.*)$ index.php?url=$1 [QSA,L]\n",
        );
        let target = rule.front_controller.clone().unwrap();
        let (line, rewritten) = front_controller_rewrite(&rule, &target, "/site", "fc");
        assert_eq!(rewritten, "/site/index.php?url={re.fc.1}&{query}");
        let line = line.expect("a capture matcher");
        assert!(line.contains("path_regexp fc ^/site/(.*)$"), "{line}");
    }

    #[test]
    fn a_plain_front_controller_needs_no_capture() {
        let rule = rule_for("RewriteRule ^ index.php [L]\n");
        let target = rule.front_controller.clone().unwrap();
        let (line, rewritten) = front_controller_rewrite(&rule, &target, "/site", "fc");
        assert!(line.is_none());
        assert_eq!(rewritten, "/site/index.php");
    }
}

#[cfg(test)]
mod no_browse_tests {
    use super::*;

    #[test]
    fn no_browse_rule_keeps_index_pages_servable() {
        let rule = HtaccessCompatibilityRule {
            request_prefix: "/site".to_string(),
            disable_indexes: true,
            ..Default::default()
        };
        let mut content = String::new();

        append_htaccess_no_browse_rules(&mut content, &[rule]);

        assert!(content.contains("path /site /site/ /site/*/"));
        assert!(content.contains("not file {"));
        assert!(content.contains("{path}/index.html {path}index.html"));
        assert!(content.contains("respond @htaccessNoBrowse_0_site 403"));
    }
}
