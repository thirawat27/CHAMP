//! Saved settings and port checks.

use super::database::ensure_selected_database_tool_installed;
use crate::config::AppSettings;
use crate::process::manager::ProcessManager;
use crate::process::runner::run_with_manager;
use crate::process::{ServiceState, ServiceType};
use serde::Serialize;
use tauri::AppHandle;

/// Data transfer object for language and sound preferences.
#[derive(Debug, Serialize)]
pub struct LanguageSettingsDto {
    pub language: String,
    pub sound_enabled: bool,
}

/// Get app settings
#[tauri::command]
pub async fn get_settings() -> Result<AppSettings, String> {
    Ok(AppSettings::load())
}

/// Save app settings and restart what runs on them.
///
/// `Ok(Some(message))` means the settings were saved but a service did not
/// come back. Reporting that as an error made the caller believe nothing was
/// saved, and keep editing a stale copy.
#[tauri::command]
pub async fn save_settings(
    mut settings: AppSettings,
    app: AppHandle,
) -> Result<Option<String>, String> {
    settings.package_selection = settings.package_selection.normalized();
    settings.package_selection.validate_path_ids()?;

    ensure_selected_database_tool_installed(&settings.package_selection, &app).await?;

    // Save the settings after any required runtime install succeeds. Language,
    // sound, and the agent connector have dedicated commands that write
    // immediately. The Settings panel holds a snapshot loaded when it opened, and
    // the install above can take minutes, so keep the values on disk right now
    // instead of reverting a change made in the meantime.
    // Validated after the merge: the client validated its own snapshot, not
    // the result of combining it with what changed on disk since.
    let settings = AppSettings::update_validated(|stored| {
        settings.language = stored.language.clone();
        settings.sound_enabled = stored.sound_enabled;
        // Written only by `set_ngrok_domain`; the panel never edits it.
        settings.ngrok_domain = stored.ngrok_domain.clone();
        settings.agent_connector_enabled = stored.agent_connector_enabled;
        settings.agent_connector_read_only = stored.agent_connector_read_only;
        settings.agent_connector_port = stored.agent_connector_port;
        settings.addons = stored.addons.clone();
        settings.xdebug = stored.xdebug.clone();
        settings.workers = stored.workers.clone();
        settings.php_extensions = stored.php_extensions.clone();
        settings.database_backup = stored.database_backup.clone();
        *stored = settings;
    })?;

    run_with_manager(&app, move |manager| restart_on_settings(manager, &settings)).await
}

/// Move the running services onto `settings`. Returns why one did not start.
fn restart_on_settings(manager: &mut ProcessManager, settings: &AppSettings) -> Option<String> {
    let running: Vec<ServiceType> = manager
        .get_all_statuses()
        .into_iter()
        .filter(|(_, info)| info.state == ServiceState::Running)
        .map(|(service, _)| service)
        .collect();
    let web_stack_was_running =
        running.contains(&ServiceType::Caddy) || running.contains(&ServiceType::PhpFpm);

    if web_stack_was_running {
        // A service that did not stop keeps its error, and `start_all` reports it.
        let _ = manager.stop_stack();
    } else {
        for service in &running {
            // A failed stop shows on the service card, and its start below fails.
            let _ = manager.stop(*service);
        }
    }
    // Only a stopped service takes its new port. Before, the old ports still
    // counted as reserved, so swapping two ports moved both to fallbacks.
    manager.update_ports(settings);
    if web_stack_was_running {
        return manager.start_all().err();
    }
    let errors: Vec<String> = running
        .into_iter()
        .filter_map(|service| manager.start(service).err())
        .collect();
    (!errors.is_empty()).then(|| errors.join("\n"))
}

/// Get language and sound preferences.
#[tauri::command]
pub async fn get_language_settings() -> Result<LanguageSettingsDto, String> {
    let settings = AppSettings::load();
    Ok(LanguageSettingsDto {
        language: settings.language,
        sound_enabled: settings.sound_enabled,
    })
}

/// Save the selected UI language.
#[tauri::command]
pub async fn save_language_setting(language: String) -> Result<(), String> {
    if language != "en" && language != "th" {
        return Err(format!("Unsupported language: {}", language));
    }

    AppSettings::update(|settings| settings.language = language).map(|_| ())
}

/// Save whether UI sound effects are enabled.
#[tauri::command]
pub async fn save_sound_setting(enabled: bool) -> Result<(), String> {
    AppSettings::update(|settings| settings.sound_enabled = enabled).map(|_| ())
}

/// Validate settings (check port conflicts, valid paths)
#[tauri::command]
pub async fn validate_settings(
    settings: AppSettings,
    app: AppHandle,
) -> Result<Vec<String>, Vec<String>> {
    validate_with_running_services(settings, &app).await
}

/// Ports held by CHAMP's own running services and add-ons, which are busy
/// without being a conflict.
pub(crate) async fn owned_ports(app: &AppHandle) -> Vec<u16> {
    let mut ports: Vec<u16> = run_with_manager(app, |manager| {
        manager
            .get_all_statuses()
            .values()
            .filter(|info| info.state == ServiceState::Running)
            .map(|info| info.port)
            .collect()
    })
    .await
    .unwrap_or_default();
    ports.extend(crate::addons::running_ports());
    ports
}

/// `validate`, minus "in use" warnings for ports CHAMP's own running services
/// hold (they are not a conflict), with the blocking port probes run on the
/// blocking pool.
pub(crate) async fn validate_with_running_services(
    settings: AppSettings,
    app: &AppHandle,
) -> Result<Vec<String>, Vec<String>> {
    let owned = owned_ports(app).await;
    tauri::async_runtime::spawn_blocking(move || settings.validate_skipping(&owned))
        .await
        .map_err(|e| vec![format!("Settings check failed: {e}")])?
}

/// Check if specific ports are available. A port one of CHAMP's own running
/// services holds counts as available: it is not a conflict.
#[tauri::command]
pub async fn check_ports(
    web_port: u16,
    php_port: u16,
    mysql_port: u16,
    postgresql_port: u16,
    app: AppHandle,
) -> serde_json::Value {
    let owned = owned_ports(&app).await;
    // Each probe can block for the connect timeout; keep them off the async
    // runtime.
    tauri::async_runtime::spawn_blocking(move || {
        let check = |port: u16| {
            let available = owned.contains(&port) || crate::config::is_port_available(port);
            serde_json::json!({ "port": port, "available": available })
        };
        serde_json::json!({
            "web": check(web_port),
            "php": check(php_port),
            "mysql": check(mysql_port),
            "postgresql": check(postgresql_port)
        })
    })
    .await
    .unwrap_or_else(|e| serde_json::json!({ "error": e.to_string() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs real binaries under a scratch `CHAMP_DATA_DIR`. Swapping two
    /// ports of a running stack must end on exactly the saved ports.
    #[test]
    #[ignore]
    fn live_swapped_ports_do_not_fall_back() {
        if std::env::var_os("CHAMP_DATA_DIR").is_none() {
            eprintln!("Set CHAMP_DATA_DIR to a scratch data folder to run this.");
            return;
        }
        let mut settings = AppSettings::load();
        (settings.web_port, settings.php_port) = (18_080, 19_000);
        settings.mysql_port = 13_306;
        let mut manager = ProcessManager::with_settings(settings.clone());
        manager.start_all().unwrap();

        std::mem::swap(&mut settings.web_port, &mut settings.php_port);
        let error = restart_on_settings(&mut manager, &settings);
        let statuses = manager.get_all_statuses();
        let stopped = manager.stop_stack();
        assert_eq!(error, None);
        assert_eq!(statuses[&ServiceType::Caddy].port, 19_000);
        assert_eq!(statuses[&ServiceType::PhpFpm].port, 18_080);
        assert_eq!(statuses[&ServiceType::MySQL].port, 13_306);
        stopped.unwrap();
    }
}
