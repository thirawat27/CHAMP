//! Saved settings and port checks.

use super::database::ensure_selected_database_tool_installed;
use crate::config::AppSettings;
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

/// Save app settings
#[tauri::command]
pub async fn save_settings(mut settings: AppSettings, app: AppHandle) -> Result<(), String> {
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
        // No Settings field edits it (only the agent's `update_settings`).
        settings.https_port = stored.https_port;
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

    run_with_manager(&app, move |manager| -> Result<(), String> {
        let running_services: Vec<ServiceType> = manager
            .get_all_statuses()
            .iter()
            .filter(|(_, s)| s.state == ServiceState::Running)
            .map(|(ty, _)| *ty)
            .collect();
        let web_stack_was_running = running_services.contains(&ServiceType::Caddy)
            || running_services.contains(&ServiceType::PhpFpm);

        manager.update_ports(&settings);

        if web_stack_was_running {
            manager.stop_stack()?;
            manager.start_all()?;
        } else {
            // Restart any standalone running database service with new port settings.
            for service in running_services {
                let _ = manager.stop(service);
                let _ = manager.start(service);
            }
        }
        Ok(())
    })
    .await?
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

/// `validate`, minus "in use" warnings for ports CHAMP's own running services
/// hold (they are not a conflict), with the blocking port probes run on the
/// blocking pool.
pub(crate) async fn validate_with_running_services(
    settings: AppSettings,
    app: &AppHandle,
) -> Result<Vec<String>, Vec<String>> {
    let owned: Vec<u16> = run_with_manager(app, |manager| {
        manager
            .get_all_statuses()
            .values()
            .filter(|info| info.state == ServiceState::Running)
            .map(|info| info.port)
            .collect()
    })
    .await
    .unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || settings.validate_skipping(&owned))
        .await
        .map_err(|e| vec![format!("Settings check failed: {e}")])?
}

/// Check if specific ports are available
#[tauri::command]
pub async fn check_ports(
    web_port: u16,
    php_port: u16,
    mysql_port: u16,
    postgresql_port: u16,
) -> serde_json::Value {
    // Each probe can block for the connect timeout; keep them off the async
    // runtime.
    tauri::async_runtime::spawn_blocking(move || {
        use crate::config::is_port_available;
        serde_json::json!({
            "web": { "port": web_port, "available": is_port_available(web_port) },
            "php": { "port": php_port, "available": is_port_available(php_port) },
            "mysql": { "port": mysql_port, "available": is_port_available(mysql_port) },
            "postgresql": { "port": postgresql_port, "available": is_port_available(postgresql_port) }
        })
    })
    .await
    .unwrap_or_else(|e| serde_json::json!({ "error": e.to_string() }))
}
