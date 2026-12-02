//! Opening a terminal window with the CHAMP runtimes on `PATH`.

use std::path::Path;

#[cfg(target_os = "windows")]
pub fn spawn_terminal(
    target_dir: &Path,
    path_env: &std::ffi::OsStr,
    phprc: Option<&Path>,
) -> Result<(), String> {
    // Absolute: `start` searches the working directory first, and that is the
    // projects folder here, so a file named cmd.exe in it would run instead.
    let system_root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let cmd = std::path::PathBuf::from(system_root)
        .join("System32")
        .join("cmd.exe");

    let mut command = std::process::Command::new(&cmd);
    // The empty string is `start`'s window title; a quoted path would be taken
    // for the title without it.
    command
        .args(["/c", "start", ""])
        .arg(&cmd)
        .env("PATH", path_env)
        .current_dir(target_dir);
    if let Some(phprc) = phprc {
        command.env("PHPRC", phprc);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to open terminal: {}", e))
}

#[cfg(target_os = "macos")]
pub fn spawn_terminal(
    target_dir: &Path,
    path_env: &std::ffi::OsStr,
    phprc: Option<&Path>,
) -> Result<(), String> {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    // Terminal.app does not inherit our environment, so hand it a tiny script
    // that sets PATH and the working directory before starting the user's shell.
    let quote = |value: &str| format!("'{}'", value.replace('\'', "'\\''"));
    let phprc = phprc
        .map(|dir| format!("export PHPRC={}\n", quote(&dir.to_string_lossy())))
        .unwrap_or_default();
    let script = format!(
        "#!/bin/sh\ncd {}\nexport PATH={}\n{}exec \"${{SHELL:-/bin/zsh}}\" -i\n",
        quote(&target_dir.to_string_lossy()),
        quote(&path_env.to_string_lossy()),
        phprc,
    );
    // `open` returns before Terminal reads the script, so a shared name lets a
    // second quick launch overwrite the first one's folder. One file per call.
    static LAUNCHES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let launch = LAUNCHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let script_path = std::env::temp_dir().join(format!(
        "champ-terminal-{}-{launch}.command",
        std::process::id()
    ));
    fs::write(&script_path, script)
        .map_err(|e| format!("Failed to prepare terminal script: {}", e))?;
    fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("Failed to prepare terminal script: {}", e))?;

    std::process::Command::new("open")
        .args(["-a", "Terminal"])
        .arg(&script_path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to open terminal: {}", e))
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn spawn_terminal(
    target_dir: &Path,
    path_env: &std::ffi::OsStr,
    phprc: Option<&Path>,
) -> Result<(), String> {
    // Most emulators start in the spawning process' working directory, which
    // avoids relying on emulator-specific flags such as --working-directory.
    const TERMINALS: [&str; 6] = [
        "x-terminal-emulator",
        "gnome-terminal",
        "konsole",
        "xfce4-terminal",
        "kitty",
        "xterm",
    ];

    let mut last_error = String::from("no terminal emulator found");
    for terminal in TERMINALS {
        let mut command = std::process::Command::new(terminal);
        command.env("PATH", path_env).current_dir(target_dir);
        if let Some(phprc) = phprc {
            command.env("PHPRC", phprc);
        }
        match command.spawn() {
            Ok(mut child) => {
                // Reap it when the window closes; a dropped Child is a zombie
                // until CHAMP exits.
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                return Ok(());
            }
            Err(e) => last_error = format!("{}: {}", terminal, e),
        }
    }
    Err(format!("Failed to open terminal ({})", last_error))
}
