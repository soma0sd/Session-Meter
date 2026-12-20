//! Local CLI discovery, output capture and process lifetime management.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::error::AppError;

pub const QUERY_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_OUTPUT_BYTES: u64 = 8 * 1024 * 1024;

static WORKING_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Fix the directory every CLI child runs in (the app data dir). Without it a child inherits the
/// app's current directory, and `claude -p` / `agy -p` would load that folder's project hooks,
/// MCP servers and CLAUDE.md.
pub fn set_working_dir(dir: PathBuf) {
    let _ = WORKING_DIR.set(dir);
}

/// The fixed working directory, created on demand; the temp dir when none was set or it cannot
/// be created. Never the inherited current directory.
pub fn working_dir() -> PathBuf {
    let dir = WORKING_DIR.get().cloned().unwrap_or_else(std::env::temp_dir);
    if std::fs::create_dir_all(&dir).is_ok() {
        dir
    } else {
        std::env::temp_dir()
    }
}

pub struct Output {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    pub fn require_success(&self, program: &str) -> Result<(), AppError> {
        if self.code == Some(0) {
            Ok(())
        } else if auth_rejected(&self.stderr) || auth_rejected(&self.stdout) {
            Err(AppError::Unauthorized)
        } else {
            // CLI diagnostics can contain account information or login URLs.
            Err(AppError::Other(format!("{program} exited unsuccessfully")))
        }
    }
}

pub fn auth_rejected(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    [
        "not signed in",
        "not logged in",
        "unauthorized",
        "not authenticated",
        "authentication required",
        "login required",
        "sign in required",
        "please log in",
        "please sign in",
        "authentication failed",
        "http 401",
    ]
    .iter()
    .any(|pattern| message.contains(pattern))
}

pub fn decode(text: &str, program: &str) -> Result<Value, AppError> {
    serde_json::from_str(text).map_err(|_| AppError::Parse(format!("invalid {program} JSON")))
}

pub fn installed(program: &str) -> bool {
    executable(program).is_some()
}

fn executable(program: &str) -> Option<PathBuf> {
    let locations = [
        ("APPDATA", "npm"),
        ("USERPROFILE", ".grok/bin"),
        ("LOCALAPPDATA", "agy/bin"),
        ("LOCALAPPDATA", "Programs/OpenAI/Codex/bin"),
        ("USERPROFILE", ".local/bin"),
    ];
    let fallback = locations.into_iter().filter_map(|(var, suffix)| {
        std::env::var_os(var).map(|base| PathBuf::from(base).join(suffix))
    });
    let path = std::env::var_os("PATH").unwrap_or_default();
    let extensions = if cfg!(windows) {
        let value = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
        // npm installs an extensionless shell script beside its Windows batch shim.
        value
            .split(';')
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .filter(|extension| matches!(extension.as_str(), ".com" | ".exe" | ".bat" | ".cmd"))
            .collect::<Vec<_>>()
    } else {
        vec![String::new()]
    };
    std::env::split_paths(&path)
        .chain(fallback)
        .filter(|dir| dir.is_absolute())
        .find_map(|dir| {
            extensions.iter().find_map(|extension| {
                let candidate = dir.join(format!("{program}{extension}"));
                candidate
                    .is_file()
                    .then(|| resolve_shim(candidate, program))
            })
        })
}

fn resolve_shim(shim: PathBuf, program: &str) -> PathBuf {
    if program != "claude"
        || !shim
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("cmd") || s.eq_ignore_ascii_case("bat"))
    {
        return shim;
    }
    let Some(dir) = shim.parent() else {
        return shim;
    };
    for path in [
        "node_modules/@anthropic-ai/claude-code/bin/claude.exe",
        "node_modules/@anthropic-ai/claude-code-win32-x64/claude.exe",
        "node_modules/@anthropic-ai/claude-code-win32-arm64/claude.exe",
    ] {
        let native = dir.join(path);
        if native.is_file() {
            return native;
        }
    }
    shim
}

pub fn run(program: &str, args: &[&str], timeout: Duration) -> Result<Output, AppError> {
    let deadline = Instant::now() + timeout;
    let mut process = Process::spawn(program, args, false)?;
    let stdout = capture(process.child.stdout.take().unwrap());
    let stderr = capture(process.child.stderr.take().unwrap());
    let code = loop {
        if let Some(status) = process.child.try_wait().map_err(AppError::cli_io)? {
            break ExitStatus::code(&status);
        }
        let remaining = remaining(deadline)?;
        std::thread::sleep(remaining.min(Duration::from_millis(20)));
    };
    Ok(Output {
        code,
        stdout: receive(&stdout, deadline)?,
        stderr: receive(&stderr, deadline)?,
    })
}

fn capture(pipe: impl Read + Send + 'static) -> Receiver<io::Result<String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = pipe
            .take(MAX_OUTPUT_BYTES + 1)
            .read_to_end(&mut bytes)
            .and_then(|_| {
                if bytes.len() as u64 > MAX_OUTPUT_BYTES {
                    return Err(io::Error::other("CLI output too large"));
                }
                Ok(String::from_utf8_lossy(&bytes).into_owned())
            });
        let _ = tx.send(result);
    });
    rx
}

fn remaining(deadline: Instant) -> Result<Duration, AppError> {
    deadline
        .checked_duration_since(Instant::now())
        .ok_or(AppError::CliTimeout)
}

fn receive<T>(rx: &Receiver<io::Result<T>>, deadline: Instant) -> Result<T, AppError> {
    rx.recv_timeout(remaining(deadline)?)
        .map_err(|error| match error {
            mpsc::RecvTimeoutError::Timeout => AppError::CliTimeout,
            mpsc::RecvTimeoutError::Disconnected => AppError::Other("CLI output closed".into()),
        })?
        .map_err(AppError::cli_io)
}

struct Process {
    child: Child,
    #[cfg(windows)]
    job: Option<windows::Win32::Foundation::HANDLE>,
    /// Background-updater watcher (agy only), stopped and joined when the process is dropped.
    updater_watch: Option<UpdaterWatch>,
}

impl Process {
    fn spawn(program: &str, args: &[&str], interactive: bool) -> Result<Self, AppError> {
        let path = executable(program).ok_or(AppError::NotInstalled)?;
        let path_is_exe = path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("exe"));
        let mut command = Command::new(path);
        // Rust invokes batch files with cmd.exe on Windows and escapes each argument.
        command
            .args(args)
            .current_dir(working_dir())
            .stdin(if interactive {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let child = spawn_command(&mut command).map_err(AppError::cli_io)?;
        // Only the native agy.exe: through a .cmd/.bat shim agy.exe itself is a child of cmd.exe.
        let watch_updater = program == "agy" && cfg!(windows) && path_is_exe;
        let mut process = Self {
            child,
            #[cfg(windows)]
            job: None,
            updater_watch: None,
        };
        // Started while the child is still suspended so no spawn can slip past the first scan.
        if watch_updater {
            let stamp = working_dir().join(UPDATER_STAMP_FILE);
            let pass = updater_pass_due(&stamp, unix_now());
            process.updater_watch = Some(UpdaterWatch::start(
                process.child.id(),
                pass.then_some(stamp),
            ));
        }
        process.attach_job()?;
        Ok(process)
    }

    #[cfg(windows)]
    fn attach_job(&mut self) -> Result<(), AppError> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };

        // The process starts suspended so a shim cannot spawn a child before joining the job.
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        unsafe {
            let job = CreateJobObjectW(None, None)
                .map_err(|_| AppError::Other("could not create CLI job".into()))?;
            let assigned = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of_val(&limits) as u32,
            )
            .and_then(|_| AssignProcessToJobObject(job, HANDLE(self.child.as_raw_handle())));
            if assigned.is_err() {
                let _ = CloseHandle(job);
                return Err(AppError::Other(
                    "could not assign CLI process to job".into(),
                ));
            }
            self.job = Some(job);
        }
        resume_process(self.child.id()).map_err(AppError::cli_io)
    }

    #[cfg(not(windows))]
    fn attach_job(&mut self) -> Result<(), AppError> {
        Ok(())
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // Joined first so no scan can still be running once the job and process are gone.
        drop(self.updater_watch.take());
        #[cfg(windows)]
        if let Some(job) = self.job.take() {
            // Closing the job also terminates descendants after an early exit or timeout.
            let _ = unsafe { windows::Win32::Foundation::CloseHandle(job) };
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// How long after start agy may launch its background updater.
const AGY_UPDATER_WINDOW: Duration = Duration::from_secs(5);
const AGY_UPDATER_POLL: Duration = Duration::from_millis(2);
/// Holds the unix time (seconds) of the last background update allowed to run.
const UPDATER_STAMP_FILE: &str = "agy_updater_pass.txt";
/// One updater run is let through per this many seconds so agy can still update itself.
const UPDATER_PASS_INTERVAL: u64 = 24 * 60 * 60;

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Whether the next updater run should be let through. A missing or unreadable stamp starts the
/// 24 hour clock now (and returns false) so a fresh install never flashes on its first query.
fn updater_pass_due(stamp: &std::path::Path, now: u64) -> bool {
    match std::fs::read_to_string(stamp)
        .ok()
        .and_then(|text| text.trim().parse::<u64>().ok())
    {
        Some(last) => now.saturating_sub(last) >= UPDATER_PASS_INTERVAL,
        None => {
            let _ = std::fs::write(stamp, now.to_string());
            false
        }
    }
}

/// agy starts `agy.exe --bg-updater` whenever 15 minutes have passed since its last update check
/// (`~/.gemini/antigravity-cli/last_check.timestamp`). That child is detached from our console
/// and runs `agy.exe --version`, which gets a brand-new visible console, so Windows Terminal
/// flashes a window every 15 minutes. `CREATE_NO_WINDOW`, a pseudo console, a hidden desktop and
/// an inherited hidden console do not reach it, so the only fix on our side is to end that child
/// right after it appears, before it launches `--version`. The query itself is unaffected.
///
/// To let agy update itself, one updater run per 24 hours is not ended: once the stamp is older
/// than that, this watcher only observes, and records the time when the updater really shows up
/// (it does not on every query), accepting one flashing window that day.
struct UpdaterWatch {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl UpdaterWatch {
    /// `pass_stamp` is set when the updater is to be let through: its path is written once the
    /// updater has been seen.
    fn start(agy_pid: u32, pass_stamp: Option<PathBuf>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = std::thread::spawn(move || {
            let deadline = Instant::now() + AGY_UPDATER_WINDOW;
            while !flag.load(Ordering::Relaxed) && Instant::now() < deadline {
                let seen = child_processes(agy_pid, "agy.exe", pass_stamp.is_none());
                if let (true, Some(stamp)) = (seen, &pass_stamp) {
                    let _ = std::fs::write(stamp, unix_now().to_string());
                    break;
                }
                std::thread::sleep(AGY_UPDATER_POLL);
            }
        });
        Self {
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for UpdaterWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Looks for direct children of `parent` whose executable is `name`, ending them when `end` is set,
/// and reports whether any was found. The image name is checked again on the opened handle, so a
/// recycled process id is never ended by mistake.
#[cfg(windows)]
fn child_processes(parent: u32, name: &str, end: bool) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };

    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut found = false;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut current = Process32FirstW(snapshot, &mut entry);
        while current.is_ok() {
            if entry.th32ParentProcessID == parent {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                if String::from_utf16_lossy(&entry.szExeFile[..len]).eq_ignore_ascii_case(name) {
                    if let Ok(handle) = OpenProcess(
                        PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                        false,
                        entry.th32ProcessID,
                    ) {
                        if image_name_is(handle, name) {
                            found = true;
                            if end {
                                let _ = TerminateProcess(handle, 1);
                            }
                        }
                        let _ = CloseHandle(handle);
                    }
                }
            }
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            current = Process32NextW(snapshot, &mut entry);
        }
        let _ = CloseHandle(snapshot);
        found
    }
}

#[cfg(not(windows))]
fn child_processes(_parent: u32, _name: &str, _end: bool) -> bool {
    false
}

/// Whether the executable file name of the process behind `handle` equals `name`.
#[cfg(windows)]
fn image_name_is(handle: windows::Win32::Foundation::HANDLE, name: &str) -> bool {
    use windows::core::PWSTR;
    use windows::Win32::System::Threading::{QueryFullProcessImageNameW, PROCESS_NAME_WIN32};

    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    let queried = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
    };
    queried.is_ok()
        && std::path::Path::new(&String::from_utf16_lossy(&buffer[..len as usize]))
            .file_name()
            .and_then(|file| file.to_str())
            .is_some_and(|file| file.eq_ignore_ascii_case(name))
}

#[cfg(windows)]
fn spawn_command(command: &mut Command) -> io::Result<Child> {
    use std::os::windows::process::CommandExt;
    use windows::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};
    command
        .creation_flags((CREATE_NO_WINDOW | CREATE_SUSPENDED).0)
        .spawn()
}

#[cfg(not(windows))]
fn spawn_command(command: &mut Command) -> io::Result<Child> {
    command.spawn()
}

#[cfg(windows)]
fn resume_process(pid: u32) -> io::Result<()> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
    };
    use windows::Win32::System::Threading::{OpenThread, ResumeThread, THREAD_SUSPEND_RESUME};

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0).map_err(io::Error::other)?;
        let mut entry = THREADENTRY32 {
            dwSize: std::mem::size_of::<THREADENTRY32>() as u32,
            ..Default::default()
        };
        let mut current = Thread32First(snapshot, &mut entry);
        let mut thread_id = None;
        while current.is_ok() {
            if entry.th32OwnerProcessID == pid {
                thread_id = Some(entry.th32ThreadID);
                break;
            }
            entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
            current = Thread32Next(snapshot, &mut entry);
        }
        let _ = CloseHandle(snapshot);
        let id = thread_id.ok_or_else(|| io::Error::other("CLI process thread missing"))?;
        let thread = OpenThread(THREAD_SUSPEND_RESUME, false, id).map_err(io::Error::other)?;
        let result = ResumeThread(thread);
        let _ = CloseHandle(thread);
        if result == u32::MAX {
            return Err(io::Error::other("could not resume CLI process"));
        }
        Ok(())
    }
}

pub struct Rpc {
    process: Process,
    lines: Receiver<io::Result<String>>,
    _stderr: Receiver<io::Result<String>>,
    deadline: Instant,
}

impl Rpc {
    pub fn start(program: &str, args: &[&str], timeout: Duration) -> Result<Self, AppError> {
        let deadline = Instant::now() + timeout;
        let mut process = Process::spawn(program, args, true)?;
        let stdout = process.child.stdout.take().unwrap();
        let stderr = capture(process.child.stderr.take().unwrap());
        let (tx, lines) = mpsc::sync_channel(64);
        std::thread::spawn(move || {
            for line in BufReader::new(stdout.take(MAX_OUTPUT_BYTES)).lines() {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            process,
            lines,
            _stderr: stderr,
            deadline,
        })
    }

    pub fn send(&mut self, message: Value) -> Result<(), AppError> {
        remaining(self.deadline)?;
        let stdin = self.process.child.stdin.as_mut().unwrap();
        writeln!(stdin, "{message}").map_err(AppError::cli_io)
    }

    pub fn response(&self, id: u64) -> Result<Value, AppError> {
        loop {
            let line = receive(&self.lines, self.deadline)?;
            if let Some(result) = rpc_response(&line, id) {
                return result;
            }
        }
    }
}

pub fn rpc_response(line: &str, id: u64) -> Option<Result<Value, AppError>> {
    let mut message: Value = serde_json::from_str(line).ok()?;
    if message.get("id").and_then(Value::as_u64) != Some(id) {
        return None;
    }
    if let Some(error) = message.get("error").filter(|error| !error.is_null()) {
        return Some(Err(
            if error.get("code").and_then(Value::as_i64) == Some(401)
                || error
                    .get("message")
                    .and_then(Value::as_str)
                    .is_some_and(auth_rejected)
            {
                AppError::Unauthorized
            } else {
                AppError::Parse("Codex app-server request failed".into())
            },
        ));
    }
    Some(
        message
            .as_object_mut()?
            .remove("result")
            .ok_or_else(|| AppError::Parse("Codex app-server response missing result".into())),
    )
}

#[cfg(test)]
pub fn print_buckets(snapshot: &crate::api::UsageSnapshot) {
    for bucket in &snapshot.buckets {
        println!("{}: {}% used", bucket.key, bucket.utilization);
    }
}

#[cfg(all(test, windows))]
mod working_dir_tests {
    use super::*;

    #[test]
    fn children_run_in_the_fixed_directory_not_the_inherited_one() {
        let dir = std::env::temp_dir().join("sessionmeter-cli-cwd-test");
        let _ = std::fs::remove_dir_all(&dir);
        set_working_dir(dir.clone());
        let output = run("cmd", &["/c", "cd"], Duration::from_secs(10)).expect("cmd runs");
        let reported = PathBuf::from(output.stdout.trim());
        assert_eq!(
            reported.canonicalize().unwrap(),
            dir.canonicalize().unwrap(),
            "child must start in the fixed directory (created on demand)"
        );
        assert_ne!(
            reported.canonicalize().unwrap(),
            std::env::current_dir().unwrap().canonicalize().unwrap()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(all(test, windows))]
mod updater_reaper_tests {
    use super::*;

    #[test]
    fn ends_only_the_named_children_of_the_given_parent() {
        // cmd runs ping as its child; ending that child lets cmd exit on its own.
        let mut parent = Command::new("cmd")
            .args(["/c", "ping", "-n", "30", "127.0.0.1"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("cmd starts");
        std::thread::sleep(Duration::from_millis(600));
        assert!(!child_processes(parent.id(), "other.exe", true));
        assert!(
            parent.try_wait().unwrap().is_none(),
            "unrelated name must not end children"
        );
        // Observing finds the child without ending it.
        assert!(child_processes(parent.id(), "PING.EXE", false));
        assert!(
            parent.try_wait().unwrap().is_none(),
            "observing must not end children"
        );
        assert!(child_processes(parent.id(), "PING.EXE", true));
        let started = Instant::now();
        while parent.try_wait().unwrap().is_none() {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "child was not ended"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = parent.kill();
    }
}

#[cfg(test)]
mod updater_pass_tests {
    use super::*;

    fn stamp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("sessionmeter-{name}-{}.txt", std::process::id()))
    }

    #[test]
    fn missing_stamp_starts_the_clock_without_passing() {
        let stamp = stamp_path("pass-missing");
        let _ = std::fs::remove_file(&stamp);
        assert!(!updater_pass_due(&stamp, 1_000_000));
        assert_eq!(std::fs::read_to_string(&stamp).unwrap(), "1000000");
        let _ = std::fs::remove_file(&stamp);
    }

    #[test]
    fn passes_only_after_a_full_day() {
        let stamp = stamp_path("pass-day");
        std::fs::write(&stamp, "1000000").unwrap();
        assert!(!updater_pass_due(
            &stamp,
            1_000_000 + UPDATER_PASS_INTERVAL - 1
        ));
        assert!(updater_pass_due(&stamp, 1_000_000 + UPDATER_PASS_INTERVAL));
        // Checking does not move the stamp; only a seen updater does.
        assert_eq!(std::fs::read_to_string(&stamp).unwrap(), "1000000");
        let _ = std::fs::remove_file(&stamp);
    }

    #[test]
    fn garbage_stamp_restarts_the_clock() {
        let stamp = stamp_path("pass-garbage");
        std::fs::write(&stamp, "not a number").unwrap();
        assert!(!updater_pass_due(&stamp, 5_000_000));
        assert_eq!(std::fs::read_to_string(&stamp).unwrap(), "5000000");
        let _ = std::fs::remove_file(&stamp);
    }
}
