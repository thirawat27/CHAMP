pub mod ports;
pub mod settings;

pub use ports::is_port_available;
pub use settings::{
    AddonSettings, AppSettings, CustomAddon, DatabaseBackupSettings, ProjectWorker, DEFAULT_PORTS,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::settings::DEFAULT_PORTS;

    #[test]
    fn test_default_ports() {
        assert_eq!(DEFAULT_PORTS.web, 8080);
        assert_eq!(DEFAULT_PORTS.php, 9000);
        assert_eq!(DEFAULT_PORTS.mysql, 3306);
        assert_eq!(DEFAULT_PORTS.postgresql, 5432);
    }

    #[test]
    fn test_default_settings() {
        let settings = AppSettings::default();
        assert_eq!(settings.web_port, 8080);
        assert_eq!(settings.php_port, 9000);
        assert_eq!(settings.mysql_port, 3306);
        assert_eq!(settings.postgresql_port, 5432);
    }
}
