//! Caddyfile generation.

use super::htaccess::{
    allow_exception_line, append_deny_pattern_rules, append_htaccess_deny_rules,
    append_htaccess_error_rules, append_htaccess_no_browse_rules, append_htaccess_route_rules,
    caddy_matcher_name, caddy_path_matcher_line, caddy_token, deny_path_regexp,
    discover_htaccess_rules, front_controller_rewrite, push_prefix_and_capture,
    HtaccessCompatibilityRule,
};
use crate::runtime::locator::RuntimePaths;
use std::path::Path;

/// Every URL path that reaches the database tools.
pub(super) const DATABASE_TOOL_PATHS: &str = "/adminer /adminer/* /phpmyadmin /phpmyadmin/*";

/// `<folder>.localhost` names, captured as `{re.project.1}`. Only plain DNS
/// labels match (see `crate::projects::domain_label`), so the name can never
/// carry a path separator or `..` into the folder lookup. No `{n,m}` counts:
/// braces in a Caddyfile token read as placeholders.
pub(super) const PROJECT_HOST_REGEXP: &str = "(?i)^([a-z0-9]([a-z0-9-]*[a-z0-9])?)[.]localhost$";

/// The `try_files` order for a domain site.
///
/// Directory indexes come before the directory itself: php_fastcgi's default
/// order sends `/` straight to PHP, which fails with "No input file
/// specified" for a site that only has `index.html`. `{path}.php` maps
/// extensionless URLs (`/view/index` → `/view/index.php`), as the path site
/// does.
pub(super) const DOMAIN_TRY_FILES: &str =
    "{path}/index.php {path}/index.html {path}/index.htm {path} {path}.php";

/// The index files that make a project's `public/` its domain web root: what
/// the `@publicRoot` matcher tries. Everything that asks "is `public/` the web
/// root?" (route rules, deny scopes, the rules fingerprint, the welcome page)
/// goes through [`serves_public`] so it agrees with what Caddy serves.
pub(super) const PUBLIC_ROOT_INDEXES: [&str; 2] = ["index.php", "index.html"];

/// Whether the domain of the project in `project_dir` serves its `public/`.
pub(super) fn serves_public(project_dir: &Path) -> bool {
    let public = project_dir.join(crate::projects::PUBLIC_DIR);
    PUBLIC_ROOT_INDEXES
        .iter()
        .any(|name| public.join(name).is_file())
}

/// A data-folder path as Caddy will see it (forward slashes). Paths go into
/// double-quoted tokens, where `"` ends the token and `{…}` is read as a
/// placeholder (a portable folder like `D:\Tools {x}\CHAMP` would serve the
/// wrong root), so such a path is refused with a clear message instead.
fn caddy_path(path: &Path, what: &str) -> Result<String, String> {
    let value = path
        .to_str()
        .ok_or_else(|| format!("Invalid {what} path"))?
        .replace('\\', "/");
    if value.contains(['"', '{', '}']) {
        return Err(format!(
            "The {what} folder path ({value}) contains \", {{ or }}, which the web server cannot use. Move the CHAMP data folder to a path without these characters."
        ));
    }
    Ok(value)
}

/// Matching any "/." path segment also covers .htaccess, .htpasswd, .env,
/// .git, and Windows trailing-dot spellings, for PHP as well as static files.
fn append_dotfile_gate(content: &mut String) {
    content.push_str("    # Never serve dotfiles (.env, .git, .htaccess, ...)\n");
    content.push_str("    @dotfiles {\n");
    content.push_str("        path */.*\n");
    content.push_str("        not path */.well-known/*\n");
    content.push_str("    }\n");
    content.push_str("    handle @dotfiles {\n");
    content.push_str("        respond 404\n");
    content.push_str("    }\n\n");
}

/// Access log, compression, and security headers; closes the site block.
fn append_site_footer(content: &mut String, log_file: &str) {
    content.push_str("    # Logging\n");
    content.push_str("    log {\n");
    // Nothing in CHAMP reads the access log, and each request adds about 1.5 KB
    // of JSON (77 MB in five weeks on a real install). Caddy's default roll
    // keeps up to 10 x 100 MB; a small cap is plenty for a dev server.
    content.push_str(&format!("        output file \"{}\" {{\n", log_file));
    content.push_str("            roll_size 10MiB\n");
    content.push_str("            roll_keep 2\n");
    content.push_str("        }\n");
    content.push_str("        format json\n");
    content.push_str("    }\n\n");
    content.push_str("    # Encode responses\n");
    content.push_str("    encode gzip\n\n");
    content.push_str("    # Security headers\n");
    content.push_str("    header {\n");
    content.push_str("        X-Content-Type-Options nosniff\n");
    content.push_str("        X-Frame-Options SAMEORIGIN\n");
    content.push_str("        Referrer-Policy no-referrer\n");
    content.push_str("    }\n");
    content.push_str("}\n");
}

/// Rules that refuse a request outright. Caddy runs `handle` blocks in the order
/// they are written and before `handle_path`, `respond`, and `file_server`, so
/// these must be emitted ahead of every other `handle`.
fn append_access_gates(content: &mut String, htaccess_rules: &[HtaccessCompatibilityRule]) {
    // The database tools log in without a real password. A Host other than this
    // machine means HTTPS Preview or a DNS-rebinding page; X-Forwarded-For means
    // the request came through a proxy such as ngrok.
    content.push_str("    # Database tools are reachable from this machine only\n");
    content.push_str("    @dbToolsNotLocal {\n");
    content.push_str(&format!("        path {}\n", DATABASE_TOOL_PATHS));
    content.push_str("        not host localhost 127.0.0.1 *.localhost\n");
    content.push_str("    }\n");
    content.push_str("    handle @dbToolsNotLocal {\n");
    content.push_str("        respond 403\n");
    content.push_str("    }\n");
    content.push_str("    @dbToolsForwarded {\n");
    content.push_str(&format!("        path {}\n", DATABASE_TOOL_PATHS));
    content.push_str("        header X-Forwarded-For *\n");
    content.push_str("    }\n");
    content.push_str("    handle @dbToolsForwarded {\n");
    content.push_str("        respond 403\n");
    content.push_str("    }\n\n");

    append_dotfile_gate(content);
    append_htaccess_deny_rules(content, htaccess_rules);
}

/// Where a rule applies on the domain site: the host (`None` for a rule at
/// the projects root, which covers every project) and the URL prefixes of its
/// directory there (`""` is the site root). When the project's `public/` is
/// its domain web root ([`serves_public`]), a directory inside it is also
/// reachable without the `/public` segment. `None` when the folder has no
/// domain.
fn domain_scopes(
    rule: &HtaccessCompatibilityRule,
    projects_dir: &Path,
) -> Option<(Option<String>, Vec<String>)> {
    let host = if rule.project_prefix == "/" {
        None
    } else {
        let label = crate::projects::domain_label(rule.project_prefix.trim_start_matches('/'))?;
        Some(format!("{label}.localhost"))
    };
    let relative = rule
        .request_prefix
        .strip_prefix(rule.project_prefix.trim_end_matches('/'))
        .unwrap_or("")
        .to_string();
    let mut prefixes = vec![relative.clone()];
    let public_root = host.is_some()
        && serves_public(&projects_dir.join(rule.project_prefix.trim_start_matches('/')));
    if let Some(inside_public) = relative
        .strip_prefix(&format!("/{}", crate::projects::PUBLIC_DIR))
        .filter(|_| public_root)
    {
        if inside_public.is_empty() || inside_public.starts_with('/') {
            prefixes.push(inside_public.to_string());
        }
    }
    Some((host, prefixes))
}

/// The `vars` a projects-root deny pattern is matched against on the domain
/// site: the request as a path below the projects folder. `{labels.1}` is the
/// host's project label (`shop` in `shop.localhost`); a project whose domain
/// serves `public/` reaches files below `<folder>/public`.
const PROJECTS_PATH_VAR: &str = "champ_projects_path";
const PROJECTS_PUBLIC_PATH_VAR: &str = "champ_projects_public_path";

/// Deny patterns of an `.htaccess` at the projects root, on the domain site.
/// Such a pattern is relative to `<folder>/…` (a `RewriteRule ^shop/x - [F]`
/// names the folder), so it is matched against the folder from the host
/// label plus the path, not against each domain's own `/`. File-name patterns
/// come out the same either way.
fn append_domain_projects_root_denies(
    content: &mut String,
    rule: &HtaccessCompatibilityRule,
    index: usize,
    public_hosts: &[String],
) {
    for (pattern_index, pattern) in rule.deny_patterns.iter().enumerate() {
        let regexp = caddy_token(&deny_path_regexp("/", pattern));
        let mut variants = vec![("DomainRootDeny", PROJECTS_PATH_VAR, "not host")];
        if !public_hosts.is_empty() {
            variants.push(("DomainRootDenyPublic", PROJECTS_PUBLIC_PATH_VAR, "host"));
        }
        for (suffix, var, host_condition) in variants {
            let matcher = format!("{}_{pattern_index}", caddy_matcher_name("/", index, suffix));
            content.push_str(&format!("    @{matcher} {{\n"));
            if !public_hosts.is_empty() {
                content.push_str(&format!(
                    "        {host_condition} {}\n",
                    public_hosts.join(" ")
                ));
            }
            content.push_str(&format!("        vars_regexp {var} {regexp}\n"));
            content.push_str("    }\n");
            content.push_str(&format!("    handle @{matcher} {{\n"));
            content.push_str("        respond 403\n");
            content.push_str("    }\n\n");
        }
    }
}

/// The `<label>.localhost` hosts of projects whose domain serves `public/`.
fn public_root_hosts(projects_dir: &Path) -> Vec<String> {
    let mut hosts: Vec<String> = std::fs::read_dir(projects_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir() && serves_public(&entry.path()))
        .filter_map(|entry| crate::projects::domain_label(&entry.file_name().to_string_lossy()))
        .map(|label| format!("{label}.localhost"))
        .collect();
    hosts.sort();
    hosts.dedup();
    hosts
}

/// `.htaccess` deny rules ("Deny from all" and forbidden files), rewritten for
/// the domain site, where a project's URLs start at `/` (or at `/` inside
/// `public/`).
fn append_domain_deny_rules(
    content: &mut String,
    rules: &[HtaccessCompatibilityRule],
    projects_dir: &Path,
) {
    let projects_root_patterns = rules
        .iter()
        .any(|rule| rule.project_prefix == "/" && !rule.deny_patterns.is_empty());
    let public_hosts = if projects_root_patterns {
        content.push_str(&format!(
            "    vars {PROJECTS_PATH_VAR} /{{labels.1}}{{path}}\n"
        ));
        content.push_str(&format!(
            "    vars {PROJECTS_PUBLIC_PATH_VAR} /{{labels.1}}/{}{{path}}\n\n",
            crate::projects::PUBLIC_DIR
        ));
        public_root_hosts(projects_dir)
    } else {
        Vec::new()
    };
    for (index, rule) in rules.iter().enumerate() {
        if !rule.deny_all && rule.deny_patterns.is_empty() {
            continue;
        }
        let Some((host, prefixes)) = domain_scopes(rule, projects_dir) else {
            continue; // no domain for this folder
        };
        for (variant, prefix) in prefixes.iter().enumerate() {
            let site_prefix = if prefix.is_empty() { "/" } else { prefix };
            let matcher_index = index * 2 + variant;
            if rule.deny_all {
                let matcher = caddy_matcher_name(&rule.request_prefix, matcher_index, "DomainDeny");
                content.push_str(&format!("    @{} {{\n", matcher));
                if let Some(host) = &host {
                    content.push_str(&format!("        host {}\n", host));
                }
                match caddy_path_matcher_line(site_prefix) {
                    Some(path_line) => content.push_str(&path_line),
                    None => content.push_str("        path /*\n"),
                }
                if let Some(allowed) = allow_exception_line(rule, site_prefix) {
                    content.push_str(&allowed);
                }
                content.push_str("    }\n");
                content.push_str(&format!("    handle @{} {{\n", matcher));
                content.push_str("        respond 403\n");
                content.push_str("    }\n\n");
            }
            if host.is_none() {
                continue; // patterns at the projects root: see below
            }
            let matcher =
                caddy_matcher_name(&rule.request_prefix, matcher_index, "DomainDenyMatch");
            append_deny_pattern_rules(content, rule, &matcher, host.as_deref(), site_prefix);
        }
        if host.is_none() {
            append_domain_projects_root_denies(content, rule, index, &public_hosts);
        }
    }
}

/// `.htaccess` front controllers (`RewriteRule ^ index.php`), rewritten for
/// each project's domain: WordPress permalinks and routers in a sub-folder
/// keep working there without a blind `index.php` fallback. The domain
/// serves `public/` when it has an index, so rules are made relative to that
/// web root, and rules outside it are skipped (they are unreachable there).
fn append_domain_route_rules(
    content: &mut String,
    rules: &[HtaccessCompatibilityRule],
    projects: &str,
    projects_dir: &Path,
    php_port: u16,
) {
    for (index, rule) in rules.iter().enumerate() {
        let Some(front_controller) = &rule.front_controller else {
            continue;
        };
        let folder = rule.project_prefix.trim_matches('/');
        // Projects-root rules have no single domain.
        if folder.is_empty() || folder.contains('/') {
            continue;
        }
        let Some(label) = crate::projects::domain_label(folder) else {
            continue;
        };
        let project_prefix = rule.project_prefix.trim_end_matches('/');
        let Some(relative) = rule.request_prefix.strip_prefix(project_prefix) else {
            continue;
        };
        let Some(target) = front_controller.strip_prefix(project_prefix) else {
            continue;
        };
        let serves_public = serves_public(&projects_dir.join(folder));
        let public = format!("/{}", crate::projects::PUBLIC_DIR);
        let (relative, target, web_root) = if serves_public {
            let inside = |path: &str| {
                path.strip_prefix(&public)
                    .filter(|rest| rest.is_empty() || rest.starts_with('/'))
                    .map(|rest| if rest.is_empty() { "/" } else { rest }.to_string())
            };
            match (inside(relative), inside(target)) {
                (Some(relative), Some(target)) => (
                    relative,
                    target,
                    format!("{projects}/{folder}/{}", crate::projects::PUBLIC_DIR),
                ),
                _ => continue,
            }
        } else {
            (
                if relative.is_empty() {
                    "/".to_string()
                } else {
                    relative.to_string()
                },
                target.to_string(),
                format!("{projects}/{folder}"),
            )
        };
        let matcher = caddy_matcher_name(&rule.request_prefix, index, "DomainFront");
        let (capture_line, target) = front_controller_rewrite(rule, &target, &relative, &matcher);
        content.push_str(&format!("    @{} {{\n", matcher));
        content.push_str(&format!("        host {label}.localhost\n"));
        push_prefix_and_capture(content, caddy_path_matcher_line(&relative), capture_line);
        content.push_str("        not path */ *.php\n");
        content.push_str("        not file {\n");
        content.push_str(&format!("            root \"{web_root}\"\n"));
        content.push_str("            try_files {path} {path}/ {path}.php\n");
        content.push_str("        }\n");
        content.push_str("    }\n");
        content.push_str(&format!("    handle @{} {{\n", matcher));
        content.push_str(&format!("        root * \"{web_root}\"\n"));
        content.push_str(&format!("        rewrite * {}\n", caddy_token(&target)));
        content.push_str(&format!("        php_fastcgi 127.0.0.1:{}\n", php_port));
        content.push_str("    }\n\n");
    }
}

/// PHP for a domain site; see [`DOMAIN_TRY_FILES`].
///
/// `front_controller_fallback` sends unknown paths to `index.php`. Only a
/// `public/` web root gets it: that layout is the front-controller convention
/// (Laravel, Symfony, Slim). A project served from its folder root behaves
/// like Apache instead: unknown paths are a 404 unless its `.htaccess` names a
/// front controller (see `append_domain_route_rules`). Before 2.1.1 every
/// project fell back blindly, so an app whose root page redirects to a
/// relative path (`Location: view/index`) looped forever
/// (`/view/view/view/...`, ERR_TOO_MANY_REDIRECTS).
fn append_domain_php(content: &mut String, php_port: u16, front_controller_fallback: bool) {
    content.push_str(&format!(
        "            php_fastcgi 127.0.0.1:{} {{\n",
        php_port
    ));
    content.push_str(&format!(
        "                try_files {}{}\n",
        DOMAIN_TRY_FILES,
        if front_controller_fallback {
            " index.php"
        } else {
            ""
        }
    ));
    content.push_str("            }\n");
}

/// The `http://<folder>.localhost:<port>` site: every project at the root of
/// its own origin, so frameworks that expect `/` (Laravel, WordPress) work
/// without a sub-path. A folder with `public/index.php` (or `.html`) is served
/// from `public/`. The folder is looked up per request, so new projects need
/// no restart.
fn append_project_domains_site(
    content: &mut String,
    projects: &str,
    projects_dir: &Path,
    address: &str,
    php_port: u16,
    log_file: &str,
    htaccess_rules: &[HtaccessCompatibilityRule],
) {
    let public = crate::projects::PUBLIC_DIR;
    content.push_str(
        "\n# Project domains: http://<folder>.localhost (browsers resolve *.localhost to\n",
    );
    content.push_str("# this machine, so no hosts file and no administrator rights are needed)\n");
    content.push_str(&format!("{address} {{\n"));
    content.push_str("    bind 127.0.0.1\n\n");
    append_dotfile_gate(content);
    append_domain_deny_rules(content, htaccess_rules, projects_dir);
    append_domain_route_rules(content, htaccess_rules, projects, projects_dir, php_port);
    content.push_str(&format!(
        "    @project vars_regexp project {{host}} \"{}\"\n",
        PROJECT_HOST_REGEXP
    ));
    content.push_str("    handle @project {\n");
    content.push_str("        @publicRoot file {\n");
    content.push_str(&format!(
        "            root \"{}/{{re.project.1}}/{}\"\n",
        projects, public
    ));
    content.push_str("            try_files");
    for index in PUBLIC_ROOT_INDEXES {
        content.push_str(&format!(" /{index}"));
    }
    content.push('\n');
    content.push_str("        }\n");
    content.push_str("        handle @publicRoot {\n");
    content.push_str(&format!(
        "            root * \"{}/{{re.project.1}}/{}\"\n",
        projects, public
    ));
    append_domain_php(content, php_port, true);
    content.push_str("            file_server\n");
    content.push_str("        }\n");
    content.push_str("        handle {\n");
    content.push_str(&format!(
        "            root * \"{}/{{re.project.1}}\"\n",
        projects
    ));
    append_domain_php(content, php_port, false);
    content.push_str("            file_server\n");
    content.push_str("        }\n");
    content.push_str("    }\n\n");
    content.push_str("    handle {\n");
    content
        .push_str("        respond \"Use a project folder name: http://<folder>.localhost\" 404\n");
    content.push_str("    }\n\n");
    append_site_footer(content, log_file);
}

/// phpMyAdmin and Adminer. Only one database tool is installed at a time, into
/// `paths.adminer`; both routes intentionally point at that directory. (R-16)
fn append_database_tool_routes(content: &mut String, tool_dir: &str, php_port: u16) {
    content.push_str("    # Database tools - must come before project root directives\n");
    content.push_str("    redir /adminer /adminer/\n");
    content.push_str("    redir /phpmyadmin /phpmyadmin/\n\n");
    for route in ["/adminer/*", "/phpmyadmin/*"] {
        content.push_str(&format!("    handle_path {route} {{\n"));
        content.push_str(&format!("        root * \"{}\"\n", tool_dir));
        content.push_str(&format!("        php_fastcgi 127.0.0.1:{}\n", php_port));
        content.push_str("        file_server\n");
        content.push_str("    }\n\n");
    }
}

/// Extensionless URLs, existing `.php` files, and `index.php` directory
/// indexes on the path site. PHP runs only when the script exists.
fn append_path_site_php(content: &mut String, php_port: u16) {
    content.push_str("    # Apache .htaccess compatibility: extensionless PHP rewrites\n");
    content.push_str("    @phpExtensionless {\n");
    content.push_str("        not path */\n");
    content.push_str("        not path *.php\n");
    content.push_str("        file {\n");
    content.push_str("            try_files {path}.php\n");
    content.push_str("        }\n");
    content.push_str("    }\n");
    content.push_str("    handle @phpExtensionless {\n");
    content.push_str("        rewrite * {file_match.relative}\n");
    content.push_str(&format!("        php_fastcgi 127.0.0.1:{}\n", php_port));
    content.push_str("    }\n\n");
    content.push_str("    # Execute PHP files only when the target script exists\n");
    content.push_str("    @phpFile {\n");
    content.push_str("        path *.php\n");
    content.push_str("        file {path}\n");
    content.push_str("    }\n");
    content.push_str("    handle @phpFile {\n");
    content.push_str(&format!("        php_fastcgi 127.0.0.1:{}\n", php_port));
    content.push_str("    }\n\n");
    content.push_str("    # Execute directory indexes only when index.php exists\n");
    content.push_str("    @phpIndex {\n");
    content.push_str("        file {\n");
    content.push_str("            try_files {path}/index.php {path}index.php\n");
    content.push_str("        }\n");
    content.push_str("    }\n");
    content.push_str("    handle @phpIndex {\n");
    content.push_str("        rewrite * {file_match.relative}\n");
    content.push_str(&format!("        php_fastcgi 127.0.0.1:{}\n", php_port));
    content.push_str("    }\n\n");
}

/// Landing page at "/" while the projects folder has no index of its own.
/// Checked per request, so dropping an index.html in the folder takes over
/// immediately without restarting Caddy.
fn append_welcome_route(content: &mut String, welcome: &str) {
    content.push_str("    # CHAMP landing page when the projects root has no index file\n");
    content.push_str("    @champWelcome {\n");
    content.push_str("        path /\n");
    content.push_str("        not file index.html index.htm index.php\n");
    content.push_str("    }\n");
    content.push_str("    handle @champWelcome {\n");
    content.push_str(&format!("        root * \"{}\"\n", welcome));
    // The page is rewritten whenever the project folders change; never let
    // the browser show an old copy.
    content.push_str("        header Cache-Control \"no-store\"\n");
    content.push_str("        rewrite * /index.html\n");
    content.push_str("        file_server\n");
    content.push_str("    }\n\n");
}

/// Generate the Caddyfile: the path site on `port`, plus the project domains
/// site when enabled.
pub(super) fn generate_caddyfile(
    path: &Path,
    paths: &RuntimePaths,
    port: u16,
    php_port: u16,
    welcome_dir: &Path,
    project_domains: bool,
    domain_port80: bool,
) -> Result<(), String> {
    let welcome = caddy_path(welcome_dir, "welcome page")?;
    let projects = caddy_path(&paths.projects_dir, "projects")?;
    let log_file = caddy_path(&paths.logs_dir.join("caddy-access.log"), "log")?;
    let database_tool = caddy_path(&paths.adminer, "database tool")?;
    let htaccess_rules = discover_htaccess_rules(&paths.projects_dir);

    let mut content = String::new();
    content.push_str("{\n");
    content.push_str("    admin off\n");
    // CHAMP regenerates the Caddyfile on every start; an autosave copy would
    // only land in the user's profile, outside the CHAMP (or portable) folder.
    content.push_str("    persist_config off\n");
    content.push_str("}\n\n");
    content.push_str(&format!(":{} {{\n", port));
    // Local development only. HTTPS Preview reaches this through 127.0.0.1 too.
    content.push_str("    bind 127.0.0.1\n\n");
    append_access_gates(&mut content, &htaccess_rules);
    append_database_tool_routes(&mut content, &database_tool, php_port);
    content.push_str("    # Root directory for serving files (default project root)\n");
    content.push_str(&format!("    root * \"{}\"\n\n", projects));
    append_htaccess_route_rules(&mut content, &htaccess_rules, php_port);
    append_path_site_php(&mut content, php_port);
    append_welcome_route(&mut content, &welcome);
    append_htaccess_no_browse_rules(&mut content, &htaccess_rules);
    // S-03: Directory browsing is disabled. Listing the whole projects tree has
    // little value as a default and is a real exposure if the site is ever
    // fronted by the HTTPS Preview / tunnel feature.
    content
        .push_str("    # File server for project files (directory browsing disabled for safety)\n");
    content.push_str("    file_server\n\n");
    append_htaccess_error_rules(&mut content, &htaccess_rules, php_port);
    append_site_footer(&mut content, &log_file);

    // Settings → General → Project domains.
    if project_domains {
        // Port 80 was free at start, so the domains also answer without a port.
        let address = if domain_port80 {
            format!("http://*.localhost:80, http://*.localhost:{port}")
        } else {
            format!("http://*.localhost:{port}")
        };
        append_project_domains_site(
            &mut content,
            &projects,
            &paths.projects_dir,
            &address,
            php_port,
            &log_file,
            &htaccess_rules,
        );
    }

    crate::fs_util::atomic_write(path, content)
        .map_err(|e| format!("Failed to write Caddyfile: {}", e))
}
