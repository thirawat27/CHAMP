use crate::constants::{
    database_port_release_timeout, database_ready_timeout, default_port_release_timeout,
    process_stop_wait_timeout, ready_poll_interval, service_ready_timeout,
};
use crate::logs::append_line as append_log_line;
use crate::process::{ServiceInfo, ServiceMap, ServiceState, ServiceType};
use crate::runtime::locator::{locate_runtime_binaries, RuntimePaths};
use caddy::start_caddy;
use logs::format_process_exit_error;
use mysql::{mysql_port_held_by_champ, start_mysql};
use php::start_php_fpm;
pub(crate) use php_config::generate_php_ini;
use platform::{
    graceful_stop_timeout_for, process_exists, request_graceful_stop, stop_adopted_process,
    stop_processes_and_settle, wait_child_with_timeout, CADDY_STOP_SETTLE, MYSQL_STOP_SETTLE,
};
use ports::{select_available_port, select_caddy_port, tcp_port_accepts, wait_for_port_release};
use postgresql::{postgresql_accepts_queries, postgresql_port_held_by_champ, start_postgresql};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::thread;
use std::time::{Duration, Instant};

mod caddy;
mod caddyfile;
mod database;
mod db_tool;
mod htaccess;
mod logs;
mod mysql;
mod php;
mod php_config;
mod platform;
mod ports;
mod postgresql;
mod welcome;

pub(crate) use caddyfile::serves_public;
pub(crate) use platform::stop_runtime_processes_by_executable;

const ALL_SERVICES: [ServiceType; 4] = [
    ServiceType::Caddy,
    ServiceType::PhpFpm,
    ServiceType::MySQL,
    ServiceType::PostgreSQL,
];

/// Set while the running Caddy also serves the project domains on port 80, so
/// every URL CHAMP reports can drop the port. Cleared when Caddy stops or dies.
static DOMAIN_PORT80: AtomicBool = AtomicBool::new(false);

/// The port the project domains actually listen on: 80 when the running Caddy
/// could bind it, else the configured web port. URL builders (welcome page,
/// agent tools, env profiles) pass their web port through this.
pub fn domain_web_port(web_port: u16) -> u16 {
    if DOMAIN_PORT80.load(Ordering::Relaxed) {
        80
    } else {
        web_port
    }
}

/// The web port of the running Caddy, 0 while it is stopped. It differs from
/// the configured one after a fallback, and links must open the real one.
static RUNNING_WEB_PORT: AtomicU16 = AtomicU16::new(0);

/// Where the website answers now, for links CHAMP opens or reports.
pub fn web_ports(configured: u16) -> crate::projects::WebPorts {
    let path = match RUNNING_WEB_PORT.load(Ordering::Relaxed) {
        0 => configured,
        running => running,
    };
    crate::projects::WebPorts {
        path,
        domain: domain_web_port(path),
    }
}

fn set_running_web(web_port: u16, domain_port80: bool) {
    RUNNING_WEB_PORT.store(web_port, Ordering::Relaxed);
    DOMAIN_PORT80.store(domain_port80, Ordering::Relaxed);
}

fn clear_running_web() {
    set_running_web(0, false);
}

/// PHP is not running as far as this manager knows, so a copy of CHAMP's own
/// PHP-FPM / php-cgi binary holding the port is left from a crash or an
/// unclean quit. Stop it, as Caddy does, instead of moving PHP to a fallback
/// port while the orphan keeps serving the old one. (Workers run the PHP CLI,
/// a different binary, so they are never matched.)
fn reclaim_port_from_stale_php(paths: &RuntimePaths, port: u16) {
    if ports::port_can_bind(port) {
        return;
    }
    if stop_runtime_processes_by_executable(&paths.php_cgi, "PHP") > 0 {
        let _ = wait_for_port_release(port, crate::constants::process_stop_wait_timeout());
    }
}

/// What the running Caddyfile was generated from (`site_rules_fingerprint`)
/// and when that was last compared with the projects folder.
struct SiteRulesSnapshot {
    fingerprint: u64,
    checked_at: Instant,
}

static SITE_RULES: std::sync::Mutex<Option<SiteRulesSnapshot>> = std::sync::Mutex::new(None);

pub(super) fn record_site_rules(projects_dir: &Path) {
    let snapshot = SiteRulesSnapshot {
        fingerprint: htaccess::site_rules_fingerprint(projects_dir),
        checked_at: Instant::now(),
    };
    *SITE_RULES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(snapshot);
}

/// True when the projects folder no longer matches the running Caddyfile.
/// Rate-limited to one scan per `SITE_RULES_RECHECK_INTERVAL`.
fn site_rules_changed(projects_dir: &Path) -> bool {
    let mut guard = SITE_RULES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(snapshot) = guard.as_mut() else {
        return false;
    };
    if snapshot.checked_at.elapsed() < crate::constants::SITE_RULES_RECHECK_INTERVAL {
        return false;
    }
    snapshot.checked_at = Instant::now();
    htaccess::site_rules_fingerprint(projects_dir) != snapshot.fingerprint
}

/// The engine chosen for the database role, independent of the web manager.
fn active_database_service(selection: &crate::runtime::packages::PackageSelection) -> ServiceType {
    if selection.is_postgresql() {
        ServiceType::PostgreSQL
    } else {
        ServiceType::MySQL
    }
}

fn stack_start_services(
    selection: &crate::runtime::packages::PackageSelection,
) -> [ServiceType; 3] {
    [
        ServiceType::PhpFpm,
        active_database_service(selection),
        ServiceType::Caddy,
    ]
}

/// A running service process with its handle and configuration
pub struct ServiceProcess {
    pub name: ServiceType,
    pub child: Option<Child>,
    pub state: ServiceState,
    pub port: u16,
    /// Path to the log file for this service
    pub log_file: Option<PathBuf>,
    /// Error message if the service is in error state
    pub error_message: Option<String>,
    external_pid: Option<u32>,
}

/// Process manager for CHAMP services
pub struct ProcessManager {
    services: HashMap<ServiceType, ServiceProcess>,
    runtime_paths: Option<RuntimePaths>,
    settings: crate::config::AppSettings,
}

impl ProcessManager {
    pub fn new() -> Self {
        Self::with_settings(crate::config::AppSettings::load())
    }

    pub fn with_settings(settings: crate::config::AppSettings) -> Self {
        let mut services = HashMap::new();

        for service_type in ALL_SERVICES {
            services.insert(
                service_type,
                ServiceProcess {
                    name: service_type,
                    child: None,
                    state: ServiceState::Stopped,
                    port: Self::port_for_service(service_type, &settings),
                    log_file: None,
                    error_message: None,
                    external_pid: None,
                },
            );
        }

        Self {
            services,
            runtime_paths: None,
            settings,
        }
    }

    fn port_for_service(service_type: ServiceType, settings: &crate::config::AppSettings) -> u16 {
        match service_type {
            ServiceType::Caddy => settings.web_port,
            ServiceType::PhpFpm => settings.php_port,
            ServiceType::MySQL => settings.mysql_port,
            ServiceType::PostgreSQL => settings.postgresql_port,
        }
    }

    /// Record the port a service actually uses. `self.settings` keeps the
    /// configured port, so a temporary conflict does not move the service for
    /// good: every start tries the configured port first.
    fn set_runtime_port(&mut self, service_type: ServiceType, port: u16) {
        if let Some(service_process) = self.services.get_mut(&service_type) {
            service_process.port = port;
        }
    }

    fn reserved_ports_except(&self, service_type: ServiceType) -> Vec<u16> {
        self.services
            .iter()
            .filter_map(|(ty, service)| (*ty != service_type).then_some(service.port))
            .collect()
    }

    /// The port a service currently uses.
    fn port_of(&self, service: ServiceType) -> u16 {
        self.services
            .get(&service)
            .map(|service| service.port)
            .unwrap_or_else(|| Self::port_for_service(service, &self.settings))
    }

    pub fn update_ports(&mut self, settings: &crate::config::AppSettings) {
        self.settings = settings.clone();
        for (service_type, service_process) in self.services.iter_mut() {
            // A running service stays on its port until it restarts; stopping it
            // must wait for the port it really holds.
            if !service_process.state.is_running() {
                service_process.port = Self::port_for_service(*service_type, settings);
            }
        }
    }

    /// Follow a package selection saved outside `update_ports`, so the next start
    /// runs the chosen engine and database tool without an app restart.
    pub fn set_package_selection(&mut self, selection: crate::runtime::packages::PackageSelection) {
        self.settings.package_selection = selection;
    }

    /// Initialize the process manager with runtime paths
    pub fn initialize(&mut self) -> Result<(), String> {
        let paths = locate_runtime_binaries()?;
        self.runtime_paths = Some(paths);

        // Ensure all required directories exist
        if let Some(ref paths) = self.runtime_paths {
            fs::create_dir_all(&paths.config_dir)
                .map_err(|e| format!("Failed to create config dir: {}", e))?;
            fs::create_dir_all(&paths.logs_dir)
                .map_err(|e| format!("Failed to create logs dir: {}", e))?;

            // Create PHP sessions directory for session storage
            let php_sessions_dir = paths.logs_dir.join("php-sessions");
            fs::create_dir_all(&php_sessions_dir)
                .map_err(|e| format!("Failed to create PHP sessions dir: {}", e))?;

            fs::create_dir_all(&paths.mysql_data_dir)
                .map_err(|e| format!("Failed to create MySQL data dir: {}", e))?;
            fs::create_dir_all(&paths.postgresql_data_dir)
                .map_err(|e| format!("Failed to create PostgreSQL data dir: {}", e))?;
            fs::create_dir_all(&paths.projects_dir)
                .map_err(|e| format!("Failed to create projects dir: {}", e))?;
        }

        Ok(())
    }

    /// Start a service, restarting whatever depends on its port if the port moved.
    pub fn start(&mut self, service: ServiceType) -> Result<(), String> {
        if self.start_service(service)? {
            self.restart_dependents(port_dependents(service));
        }
        Ok(())
    }

    fn restart_dependents(&mut self, dependents: &[ServiceType]) {
        for_each_dependent(dependents, |service| {
            self.restart_after_port_change(service)
        });
    }

    /// A running dependent keeps talking to the old port until it restarts.
    /// Returns whether the restart moved it to another port itself.
    fn restart_after_port_change(&mut self, service: ServiceType) -> bool {
        if !self.status(service).is_running() {
            return false;
        }
        // Not `restart`: a dependent must not start another round of restarts.
        let result = self
            .stop(service)
            .and_then(|()| self.start_service(service));
        match result {
            Ok(moved) => moved,
            Err(error) => {
                if let Some(paths) = self.runtime_paths.as_ref() {
                    append_log_line(
                        &paths.logs_dir.join("port-fallback.log"),
                        &format!(
                            "Could not restart {} after a port change: {}",
                            service.display_name(),
                            error
                        ),
                    );
                }
                false
            }
        }
    }

    /// The port to start `service` on: the configured one when possible.
    fn select_start_port(&self, service: ServiceType, paths: &RuntimePaths) -> Result<u16, String> {
        let configured_port = Self::port_for_service(service, &self.settings);
        let reserved_ports = self.reserved_ports_except(service);
        match service {
            ServiceType::Caddy => select_caddy_port(configured_port, &paths.caddy, &reserved_ports),
            // CHAMP's own database still serving this port is reused by its start
            // function, so it must not count as a conflict.
            ServiceType::MySQL if mysql_port_held_by_champ(paths, configured_port) => {
                Ok(configured_port)
            }
            ServiceType::PostgreSQL if postgresql_port_held_by_champ(paths, configured_port) => {
                Ok(configured_port)
            }
            ServiceType::PhpFpm => {
                reclaim_port_from_stale_php(paths, configured_port);
                select_available_port(service, configured_port, &reserved_ports)
            }
            ServiceType::MySQL | ServiceType::PostgreSQL => {
                select_available_port(service, configured_port, &reserved_ports)
            }
        }
    }

    fn apply_start_port(&mut self, service: ServiceType, port: u16, logs_dir: &Path) {
        let configured_port = Self::port_for_service(service, &self.settings);
        if port == configured_port {
            self.set_runtime_port(service, port);
        } else {
            self.record_port_fallback(service, configured_port, port, logs_dir);
        }
    }

    /// Returns whether the service moved to a different port than it last used.
    fn start_service(&mut self, service: ServiceType) -> Result<bool, String> {
        match self.launch_service(service)? {
            Some(moved) => {
                self.await_service_ready(service)?;
                Ok(moved)
            }
            None => Ok(false),
        }
    }

    /// Spawn `service` without waiting for it to accept connections. `None`
    /// when it was already running, else whether it moved to another port.
    /// Follow with `await_service_ready`.
    fn launch_service(&mut self, service: ServiceType) -> Result<Option<bool>, String> {
        let service_snapshot = self
            .services
            .get(&service)
            .ok_or_else(|| format!("Service {:?} not found", service))?;
        if service_snapshot.state.is_running() {
            return Ok(None);
        }
        let previous_port = service_snapshot.port;

        // Always re-resolve: a PHP switch or a runtime installed since the last
        // start changes which binaries the next start must use.
        self.initialize()?;

        // Clone the paths we need before the mutable borrow
        let paths = self
            .runtime_paths
            .as_ref()
            .ok_or("Runtime paths not initialized")?
            .clone();

        let selected_port = self.select_start_port(service, &paths)?;
        self.apply_start_port(service, selected_port, &paths.logs_dir);

        let web_port = self.port_of(ServiceType::Caddy);
        let php_port = self.port_of(ServiceType::PhpFpm);
        let mysql_port = self.port_of(ServiceType::MySQL);
        let postgresql_port = self.port_of(ServiceType::PostgreSQL);
        let service_process = self
            .services
            .get_mut(&service)
            .ok_or_else(|| format!("Service {:?} not found", service))?;

        service_process.state = ServiceState::Starting;

        // Spawn the appropriate service
        let result = match service {
            ServiceType::Caddy => start_caddy(
                service_process,
                &paths,
                php_port,
                mysql_port,
                postgresql_port,
                &self.settings.package_selection,
                self.settings.project_domains,
            ),
            ServiceType::PhpFpm => start_php_fpm(
                service_process,
                &paths,
                web_port,
                mysql_port,
                postgresql_port,
            ),
            ServiceType::MySQL => start_mysql(service_process, &paths),
            ServiceType::PostgreSQL => start_postgresql(service_process, &paths),
        };

        match result {
            Ok(()) => Ok(Some(selected_port != previous_port)),
            Err(e) => {
                service_process.state = ServiceState::Error;
                service_process.error_message = Some(e.clone());
                Err(e)
            }
        }
    }

    /// Wait for a service `launch_service` spawned to accept connections.
    fn await_service_ready(&mut self, service: ServiceType) -> Result<(), String> {
        let postgresql_data_dir = self
            .runtime_paths
            .as_ref()
            .filter(|_| service == ServiceType::PostgreSQL)
            .map(|paths| paths.postgresql_data_dir.clone());
        let service_process = self
            .services
            .get_mut(&service)
            .ok_or_else(|| format!("Service {:?} not found", service))?;
        let answers = |port: u16| {
            tcp_port_accepts(port)
                && postgresql_data_dir
                    .as_deref()
                    .is_none_or(postgresql_accepts_queries)
        };
        match wait_until_ready(service_process, ready_timeout_for(service), answers) {
            Ok(()) => {
                service_process.state = ServiceState::Running;
                service_process.error_message = None;
                if service == ServiceType::Caddy {
                    crate::tunnel::stop_if_not_forwarding_to(service_process.port);
                }
                Ok(())
            }
            Err(e) => {
                service_process.state = ServiceState::Error;
                service_process.error_message = Some(e.clone());
                Err(e)
            }
        }
    }

    /// Stop a service
    pub fn stop(&mut self, service: ServiceType) -> Result<(), String> {
        let paths = self.runtime_paths.clone();
        let service_process = self
            .services
            .get_mut(&service)
            .ok_or_else(|| format!("Service {:?} not found", service))?;

        // Error/Starting still clean up: a service that reported an error can
        // leave its process (or a stray copy) running, and Stop must clear it.
        if service_process.state == ServiceState::Stopped {
            return Ok(());
        }

        service_process.state = ServiceState::Stopping;
        let port = service_process.port;
        let had_process = service_process.child.is_some() || service_process.external_pid.is_some();

        let target_pid = service_process
            .child
            .as_ref()
            .map(Child::id)
            .or(service_process.external_pid);
        let grace = graceful_stop_timeout_for(service);
        let graceful =
            target_pid.is_some_and(|pid| request_graceful_stop(service, paths.as_ref(), port, pid));

        let mut survivor = None;
        if let Some(child) = service_process.child.as_mut() {
            let exit_timeout = if graceful {
                grace
            } else {
                let _ = child.kill();
                process_stop_wait_timeout()
            };
            if !wait_child_with_timeout(child, exit_timeout) {
                survivor = Some(child.id());
            }
        }
        if let Some(pid) = service_process.external_pid {
            // An adopted process is known by PID only. If it died while CHAMP
            // sat in the tray, the PID may now be an unrelated program, and
            // the kill below takes its whole tree: confirm it is still ours.
            if !adopted_pid_is_ours(service, paths.as_ref(), pid)
                || stop_adopted_process(pid, graceful, grace)
            {
                service_process.external_pid = None;
            } else {
                survivor = Some(pid);
            }
        }

        if let Some(paths) = paths.as_ref() {
            match service {
                ServiceType::MySQL => {
                    stop_processes_and_settle(&paths.mysql, "MySQL", MYSQL_STOP_SETTLE);
                }
                ServiceType::PostgreSQL => {
                    stop_runtime_processes_by_executable(&paths.postgresql, "PostgreSQL");
                }
                ServiceType::Caddy => {
                    clear_running_web();
                    stop_processes_and_settle(&paths.caddy, "Caddy", CADDY_STOP_SETTLE);
                }
                ServiceType::PhpFpm => {
                    stop_runtime_processes_by_executable(&paths.php_cgi, "PHP");
                }
            }
        }
        let release_timeout = match service {
            ServiceType::MySQL | ServiceType::PostgreSQL => database_port_release_timeout(),
            ServiceType::Caddy | ServiceType::PhpFpm => default_port_release_timeout(),
        };
        let port_released = wait_for_port_release(port, release_timeout);

        // Report what really happened. Saying "Stopped" here would leave the port
        // busy with no explanation, and a repeated Stop would return early.
        if let Some(pid) = survivor {
            let message = format!(
                "{} (pid {}) did not stop. End it manually and try again.",
                service.display_name(),
                pid
            );
            service_process.state = ServiceState::Error;
            service_process.error_message = Some(message.clone());
            return Err(message);
        }

        service_process.child = None;
        if had_process && !port_released {
            let message = format!(
                "{} stopped, but port {} is still in use by another process.",
                service.display_name(),
                port
            );
            service_process.state = ServiceState::Error;
            service_process.error_message = Some(message.clone());
            return Err(message);
        }

        service_process.state = ServiceState::Stopped;
        service_process.error_message = None;

        Ok(())
    }

    /// Restart a service
    pub fn restart(&mut self, service: ServiceType) -> Result<(), String> {
        self.stop(service)?;
        self.start(service)?;
        Ok(())
    }

    pub fn start_all(&mut self) -> Result<(), String> {
        self.initialize()?;
        let running_before: Vec<ServiceType> = ALL_SERVICES
            .into_iter()
            .filter(|service| self.status(*service).is_running())
            .collect();
        let moved = self.prepare_stack_ports()?;

        // The database takes longest to get ready (about 2 s for MySQL) and
        // nothing needs it to be ready to start: every port was picked above.
        // So it is launched first, PHP and the web server start while it
        // loads, and only then is it waited for.
        let database = active_database_service(&self.settings.package_selection);
        let database_launch = self.launch_service(database)?;
        let mut others = Ok(());
        for service in stack_start_services(&self.settings.package_selection) {
            if service != database {
                others = self.start(service);
                if others.is_err() {
                    break;
                }
            }
        }
        // Wait even when another service failed, so the database card ends up
        // Running or Error rather than stuck on Starting.
        let database_ready =
            database_launch.map(|moved| (self.await_service_ready(database), moved));
        others?;
        if let Some((ready, moved)) = database_ready {
            ready?;
            if moved {
                self.restart_dependents(port_dependents(database));
            }
        }

        // Services started above already got the new ports; only one that was
        // running before this call can still be pointing at an old port.
        let mut stale: Vec<ServiceType> = Vec::new();
        for service in moved {
            for dependent in port_dependents(service) {
                if running_before.contains(dependent) && !stale.contains(dependent) {
                    stale.push(*dependent);
                }
            }
        }
        self.restart_dependents(&stale);
        Ok(())
    }

    /// Restart the web server and PHP. A healthy database keeps running: about
    /// 1.6 s of a full restart was mysqld shutting down and loading again,
    /// and nothing a restart is for (php.ini, extensions, site rules, a stuck
    /// PHP) needs that. A stopped or failed database is started as usual; the
    /// database card's own Restart still restarts it.
    pub fn restart_all(&mut self) -> Result<(), String> {
        self.update_health();
        let database = active_database_service(&self.settings.package_selection);
        let keep_database = self.status(database) == ServiceState::Running;
        for service in ALL_SERVICES {
            if keep_database && service == database {
                continue;
            }
            if self.status(service) != ServiceState::Stopped {
                let _ = self.stop(service);
            }
        }
        self.start_all()
    }

    /// Pick ports for the stack before anything starts, so every service is
    /// configured with its neighbors' final ports. Returns the services that moved.
    fn prepare_stack_ports(&mut self) -> Result<Vec<ServiceType>, String> {
        let paths = self
            .runtime_paths
            .as_ref()
            .ok_or("Runtime paths not initialized")?
            .clone();

        let mut moved = Vec::new();
        for service in stack_start_services(&self.settings.package_selection) {
            let Some(service_process) = self.services.get(&service) else {
                continue;
            };
            if service_process.state.is_running() {
                continue;
            }

            let previous_port = service_process.port;
            let selected_port = self.select_start_port(service, &paths)?;
            self.apply_start_port(service, selected_port, &paths.logs_dir);
            if selected_port != previous_port {
                moved.push(service);
            }
        }

        Ok(moved)
    }

    fn record_port_fallback(
        &mut self,
        service: ServiceType,
        current_port: u16,
        selected_port: u16,
        logs_dir: &Path,
    ) {
        let message = format!(
            "{} port {} is in use; using fallback port {}.",
            service.display_name(),
            current_port,
            selected_port
        );
        let log_path = logs_dir.join("port-fallback.log");
        append_log_line(&log_path, &message);
        // Not stored as the service's error: a successful start clears it at
        // once. The dashboard reports the move itself, by comparing each
        // running port with the configured one (useServices).
        self.set_runtime_port(service, selected_port);
    }

    /// Get the status of a service
    pub fn status(&self, service: ServiceType) -> ServiceState {
        self.services
            .get(&service)
            .map(|s| s.state.clone())
            .unwrap_or(ServiceState::Stopped)
    }

    /// Get all service statuses
    pub fn get_all_statuses(&self) -> ServiceMap {
        self.services
            .iter()
            .map(|(ty, proc)| {
                (
                    *ty,
                    ServiceInfo {
                        service_type: *ty,
                        state: proc.state.clone(),
                        port: proc.port,
                        error_message: proc.error_message.clone(),
                    },
                )
            })
            .collect()
    }

    /// Rewrite the landing page at `http://localhost:<port>/` when the project
    /// folders changed. It is a file snapshot, so without this a folder added
    /// after Caddy started never showed up until the next restart. Called on
    /// every status poll: one directory listing, and a write only on change.
    pub fn refresh_welcome_page(&self) {
        if !self.status(ServiceType::Caddy).is_running() {
            return;
        }
        let Some(paths) = self.runtime_paths.as_ref() else {
            return;
        };
        if let Err(error) = welcome::write_welcome_page(
            paths,
            &self.settings.package_selection.phpmyadmin,
            self.port_of(ServiceType::Caddy),
            self.settings.project_domains,
        ) {
            eprintln!("Could not refresh the welcome page: {error}");
        }
    }

    /// Restart Caddy when a project's `.htaccess` (or its `public/` web root)
    /// changed since Caddy started. Those rules are written into the
    /// Caddyfile, so without this a new folder's "Deny from all" would not
    /// protect it, and a new front controller would 404, until a manual
    /// restart. Called from the status poll; the scan itself is rate-limited.
    pub fn reload_web_server_if_rules_changed(&mut self) {
        if !self.status(ServiceType::Caddy).is_running() {
            return;
        }
        let Some(projects_dir) = self
            .runtime_paths
            .as_ref()
            .map(|paths| paths.projects_dir.clone())
        else {
            return;
        };
        if site_rules_changed(&projects_dir) {
            if let Err(error) = self.restart(ServiceType::Caddy) {
                eprintln!("Could not reload the web server after an .htaccess change: {error}");
            }
        }
    }

    /// Update process health (check if processes are still running)
    pub fn update_health(&mut self) {
        for service_process in self.services.values_mut() {
            if let Some(ref mut child) = service_process.child {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        // Process has exited
                        if service_process.name == ServiceType::Caddy {
                            clear_running_web();
                        }
                        service_process.state = ServiceState::Error;
                        service_process.error_message = Some(format_process_exit_error(
                            &format!(
                                "{} process exited unexpectedly",
                                service_process.name.display_name()
                            ),
                            status,
                            service_process.log_file.as_deref(),
                        ));
                        service_process.child = None;
                    }
                    Ok(None) => {
                        // Still running
                        service_process.state = ServiceState::Running;
                        service_process.error_message = None;
                    }
                    Err(_) => {
                        // Error checking status
                        service_process.state = ServiceState::Error;
                        service_process.error_message =
                            Some("Failed to check process status".to_string());
                    }
                }
            } else if let Some(pid) = service_process.external_pid {
                if process_exists(pid) {
                    service_process.state = ServiceState::Running;
                    service_process.error_message = None;
                } else {
                    service_process.state = ServiceState::Error;
                    service_process.error_message = Some(format!(
                        "{} process exited unexpectedly (pid {})",
                        service_process.name.display_name(),
                        pid
                    ));
                    service_process.external_pid = None;
                }
            }
        }
    }

    /// Stop every service that is not stopped, including a database that was
    /// active before an engine switch. Every one is tried, even after a
    /// failure; the error names each service that did not stop.
    pub fn stop_stack(&mut self) -> Result<(), String> {
        let errors: Vec<String> = ALL_SERVICES
            .into_iter()
            .filter(|service| self.status(*service) != ServiceState::Stopped)
            .collect::<Vec<_>>()
            .into_iter()
            .filter_map(|service| self.stop(service).err())
            .collect();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("\n"))
        }
    }
}

/// Services configured with another service's port when they start: PHP gets
/// the database and web ports through its environment and php.ini, and Caddy
/// gets the PHP port and writes the database port into the database tool config.
fn port_dependents(service: ServiceType) -> &'static [ServiceType] {
    match service {
        ServiceType::MySQL | ServiceType::PostgreSQL => &[ServiceType::PhpFpm, ServiceType::Caddy],
        ServiceType::PhpFpm => &[ServiceType::Caddy],
        ServiceType::Caddy => &[ServiceType::PhpFpm],
    }
}

/// Restart each dependent once, through `restart` (which returns whether that
/// moved the service to another port). When one moved, whatever depends on it
/// is restarted too, unless its own turn is still to come. One level only: two
/// services that depend on each other cannot restart each other forever.
fn for_each_dependent(dependents: &[ServiceType], mut restart: impl FnMut(ServiceType) -> bool) {
    for (index, service) in dependents.iter().enumerate() {
        if !restart(*service) {
            continue;
        }
        for next in port_dependents(*service) {
            if !dependents[index + 1..].contains(next) {
                restart(*next);
            }
        }
    }
}

fn ready_timeout_for(service: ServiceType) -> Duration {
    match service {
        ServiceType::MySQL | ServiceType::PostgreSQL => database_ready_timeout(),
        ServiceType::Caddy | ServiceType::PhpFpm => service_ready_timeout(),
    }
}

/// Wait until a just-spawned service accepts connections, so a bad config or a
/// bind failure is reported by Start itself, and the next caller (an agent's
/// `create_database` right after `start_stack`) finds the service usable.
///
/// A service still loading at the timeout is left running: slow is not failed.
fn wait_until_ready(
    service_process: &mut ServiceProcess,
    timeout: Duration,
    answers: impl Fn(u16) -> bool,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    loop {
        let Some(child) = service_process.child.as_mut() else {
            // Adopted process: it was already serving when it was adopted.
            return Ok(());
        };
        match child.try_wait() {
            Ok(Some(status)) => {
                service_process.child = None;
                return Err(format_process_exit_error(
                    &format!(
                        "{} exited during start",
                        service_process.name.display_name()
                    ),
                    status,
                    service_process.log_file.as_deref(),
                ));
            }
            Ok(None) => {}
            Err(error) => {
                return Err(format!(
                    "Failed to check {} process: {}",
                    service_process.name.display_name(),
                    error
                ));
            }
        }

        if answers(service_process.port) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            eprintln!(
                "{} is still loading after {:?}; leaving it running",
                service_process.name.display_name(),
                timeout
            );
            return Ok(());
        }
        thread::sleep(ready_poll_interval());
    }
}

/// Whether `pid` still runs this service's CHAMP binary. When that cannot be
/// checked (no paths, or the process list failed), it is assumed to be, as
/// before, so a real database is never left running.
fn adopted_pid_is_ours(service: ServiceType, paths: Option<&RuntimePaths>, pid: u32) -> bool {
    let Some(paths) = paths else {
        return true;
    };
    let executable = match service {
        ServiceType::MySQL => &paths.mysql,
        ServiceType::PostgreSQL => &paths.postgresql,
        ServiceType::Caddy => &paths.caddy,
        ServiceType::PhpFpm => &paths.php_cgi,
    };
    platform::find_process_ids_by_executable(executable)
        .map(|pids| pids.contains(&pid))
        .unwrap_or(true)
}

fn adopt_existing_process(service_process: &mut ServiceProcess, pid: u32, log_path: PathBuf) {
    crate::process::job::bind_pid_to_app_lifetime(pid);
    service_process.child = None;
    service_process.external_pid = Some(pid);
    service_process.log_file = Some(log_path);
}

fn attach_started_process(
    service_process: &mut ServiceProcess,
    mut child: Child,
    log_path: PathBuf,
    service_label: &str,
) -> Result<(), String> {
    match child.try_wait() {
        Ok(Some(status)) => Err(format_process_exit_error(
            &format!("{} exited immediately", service_label),
            status,
            Some(&log_path),
        )),
        Ok(None) => {
            crate::process::job::bind_child_to_app_lifetime(&child);
            service_process.child = Some(child);
            service_process.log_file = Some(log_path);
            Ok(())
        }
        Err(e) => Err(format!("Failed to check {} process: {}", service_label, e)),
    }
}

impl Default for ProcessManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod edge_case_tests;
#[cfg(test)]
mod integration_tests;
#[cfg(test)]
mod tests;
