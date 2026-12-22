//! Helpers for spawning background processes.

use std::process::{Child, Command, Stdio};

/// Keep a console window from flashing up for a background process on Windows.
#[cfg(target_os = "windows")]
pub fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x08000000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(target_os = "windows"))]
pub fn hide_console(_command: &mut Command) {}

/// Give the process its own group on Unix, so `kill_tree` can stop the
/// commands it starts. Windows tracks the tree itself.
pub fn own_process_group(command: &mut Command) {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
    #[cfg(not(unix))]
    let _ = command;
}

/// Kill the process with everything it started. `artisan queue:listen`,
/// Composer, and similar commands run their work as child processes, which a
/// kill of the parent alone leaves running until CHAMP exits. Windows:
/// `taskkill /T`; Unix: the group made by `own_process_group`.
pub fn kill_tree(child: &mut Child) {
    let pid = child.id().to_string();
    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new("taskkill");
        command.args(["/PID", &pid, "/T", "/F"]);
        command
    };
    #[cfg(unix)]
    let mut command = {
        let mut command = Command::new("kill");
        command.args(["-KILL", "--", &format!("-{pid}")]);
        command
    };
    command.stdout(Stdio::null()).stderr(Stdio::null());
    hide_console(&mut command);
    let _ = command.status();
    // The direct child, in case the tree kill was not possible.
    let _ = child.kill();
}
