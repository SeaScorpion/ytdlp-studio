//! Child processes: hidden windows, and stopping a whole process tree.
use std::path::Path;
use std::process::{Command, Stdio};

pub fn command(program: &Path) -> Command {
    let mut c = Command::new(program);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    c.env("PYTHONIOENCODING", "utf-8").env("PYTHONUTF8", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    c
}

/// yt-dlp starts helpers (and its Windows build starts itself again), so the
/// whole tree has to go.
pub fn kill_tree(pid: u32) {
    #[cfg(windows)]
    let mut c = {
        let mut c = command(Path::new("taskkill"));
        c.args(["/PID", &pid.to_string(), "/T", "/F"]);
        c
    };
    #[cfg(unix)]
    let mut c = {
        let mut c = command(Path::new("kill"));
        c.args(["-KILL", "--", &format!("-{pid}")]);
        c
    };
    let _ = c.stdout(Stdio::null()).stderr(Stdio::null()).status();
}
