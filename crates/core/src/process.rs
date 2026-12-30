//! Child processes: hidden windows, low priority, and making sure none of
//! them outlives the app.
use std::collections::HashSet;
use std::io;
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Whether helpers should give way to other programs.
static GENTLE: AtomicBool = AtomicBool::new(true);
/// Helpers started with `output`, which nobody else keeps track of.
static LIVE: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

pub fn set_gentle(on: bool) {
    GENTLE.store(on, Ordering::Relaxed);
}

pub fn command(program: &Path) -> Command {
    let mut c = Command::new(program);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    c.env("PYTHONIOENCODING", "utf-8").env("PYTHONUTF8", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW, and BELOW_NORMAL_PRIORITY_CLASS, which children inherit.
        c.creation_flags(0x0800_0000 | if GENTLE.load(Ordering::Relaxed) { 0x4000 } else { 0 });
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    c
}

/// Starts a helper that Windows will close together with the app, however the
/// app ends.
pub fn spawn(c: &mut Command) -> io::Result<Child> {
    let child = c.spawn()?;
    #[cfg(windows)]
    job::adopt(&child);
    Ok(child)
}

/// Runs a helper to its end. `kill_all` can still stop it.
pub fn output(c: &mut Command) -> io::Result<Output> {
    let child = spawn(c)?;
    let pid = child.id();
    let live = |f: &dyn Fn(&mut HashSet<u32>)| f(LIVE.lock().unwrap_or_else(|p| p.into_inner()).get_or_insert_with(HashSet::new));
    live(&|l| { l.insert(pid); });
    let out = child.wait_with_output();
    live(&|l| { l.remove(&pid); });
    out
}

pub fn kill_all() {
    let pids: Vec<u32> = LIVE.lock().unwrap_or_else(|p| p.into_inner()).iter().flatten().copied().collect();
    pids.into_iter().for_each(kill_tree);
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

/// Tells the person why the app cannot start, before it has a window.
pub fn alert(text: &str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (body, title) = (wide(text), wide("YTDLP Studio"));
        // SAFETY: both strings end in NUL and outlive the call.
        unsafe { MessageBoxW(std::ptr::null_mut(), body.as_ptr(), title.as_ptr(), MB_ICONERROR) };
    }
    #[cfg(not(windows))]
    eprintln!("{text}");
}

/// Opens a web address in the person's default browser.
pub fn open_url(url: &str) -> io::Result<()> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (verb, target) = (wide("open"), wide(url));
        // SAFETY: both strings end in NUL and outlive the call.
        let r = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), target.as_ptr(), std::ptr::null(), std::ptr::null(), 1) };
        if r as isize <= 32 {
            return Err(io::Error::other("Windows could not open the browser"));
        }
    }
    #[cfg(not(windows))]
    Command::new("xdg-open").arg(url).spawn()?;
    Ok(())
}

/// A Windows job object. Windows ends everything in it when the app's handle
/// goes away, which also happens after a crash.
#[cfg(windows)]
pub mod job {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use std::sync::OnceLock;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::JobObjects::*;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SET_INFORMATION};

    #[link(name = "ntdll")]
    extern "system" {
        fn NtSetInformationProcess(process: *mut c_void, class: i32, info: *const c_void, len: u32) -> i32;
    }
    const IO_PRIORITY: i32 = 33;

    /// The handle as a number, so it can be shared between threads. Never closed.
    static JOB: OnceLock<usize> = OnceLock::new();

    fn handle() -> usize {
        *JOB.get_or_init(|| {
            // SAFETY: plain Win32 calls; `info` is the structure this class expects.
            let h = unsafe {
                let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if !h.is_null() {
                    let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                    SetInformationJobObject(h, JobObjectExtendedLimitInformation, &info as *const _ as *const c_void, std::mem::size_of_val(&info) as u32);
                }
                h as usize
            };
            if h != 0 {
                // yt-dlp starts ffmpeg by itself, so look for newcomers regularly.
                std::thread::spawn(|| loop {
                    std::thread::sleep(Duration::from_secs(1));
                    if GENTLE.load(Ordering::Relaxed) {
                        members().into_iter().for_each(low_io);
                    }
                });
            }
            h
        })
    }

    pub fn adopt(child: &Child) {
        let h = handle();
        if h != 0 {
            // SAFETY: both handles are open.
            unsafe { AssignProcessToJobObject(h as *mut c_void, child.as_raw_handle() as *mut c_void) };
        }
        if GENTLE.load(Ordering::Relaxed) {
            low_io(child.id());
        }
    }

    /// Ids of every helper that is running, including ones helpers started.
    pub fn members() -> Vec<u32> {
        // Two counts, then up to 510 ids.
        let mut buf = [0usize; 512];
        let len = std::mem::size_of_val(&buf) as u32;
        // SAFETY: the buffer is aligned for the structure and its size is given.
        unsafe {
            if QueryInformationJobObject(handle() as *mut c_void, JobObjectBasicProcessIdList, buf.as_mut_ptr() as *mut c_void, len, std::ptr::null_mut()) == 0 {
                return vec![];
            }
            let list = &*(buf.as_ptr() as *const JOBOBJECT_BASIC_PROCESS_ID_LIST);
            let n = (list.NumberOfProcessIdsInList as usize).min(500);
            std::slice::from_raw_parts(list.ProcessIdList.as_ptr(), n).iter().map(|p| *p as u32).collect()
        }
    }

    /// Lets other programs use the disk first.
    fn low_io(pid: u32) {
        // SAFETY: the handle is checked and closed; the value is a 32-bit priority hint.
        unsafe {
            let p = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
            if !p.is_null() {
                let low: u32 = 1;
                NtSetInformationProcess(p, IO_PRIORITY, &low as *const u32 as *const c_void, 4);
                CloseHandle(p);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use windows_sys::Win32::System::Threading::{GetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS, PROCESS_QUERY_INFORMATION};
        #[link(name = "ntdll")]
        extern "system" {
            fn NtQueryInformationProcess(process: *mut c_void, class: i32, info: *mut c_void, len: u32, ret: *mut u32) -> i32;
        }

        /// (disk priority, processor priority)
        fn priority(pid: u32) -> Option<(u32, u32)> {
            unsafe {
                let p = OpenProcess(PROCESS_QUERY_INFORMATION, 0, pid);
                if p.is_null() {
                    return None;
                }
                let mut v = 99u32;
                NtQueryInformationProcess(p, IO_PRIORITY, &mut v as *mut u32 as *mut c_void, 4, std::ptr::null_mut());
                let c = GetPriorityClass(p);
                CloseHandle(p);
                Some((v, c))
            }
        }

        #[test]
        fn helpers_and_their_children_are_gentle_and_close_with_the_app() {
            set_gentle(true);
            let mut c = command(Path::new("cmd"));
            let mut child = spawn(c.args(["/c", "ping -n 60 127.0.0.1"])).unwrap();
            let end = std::time::Instant::now() + Duration::from_secs(20);
            loop {
                let m = members();
                let all: Vec<_> = m.iter().filter_map(|p| priority(*p)).collect();
                if m.len() >= 2 && all.iter().all(|p| *p == (1, BELOW_NORMAL_PRIORITY_CLASS)) {
                    break;
                }
                assert!(std::time::Instant::now() < end, "{m:?} {all:?}");
                std::thread::sleep(Duration::from_millis(200));
            }
            // Closing the job is what Windows does when the app goes away.
            unsafe { TerminateJobObject(handle() as *mut c_void, 1) };
            child.wait().unwrap();
            std::thread::sleep(Duration::from_millis(500));
            assert!(members().is_empty());
        }
    }
}
