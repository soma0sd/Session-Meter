//! Local CLI discovery, output capture and process lifetime management.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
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
}

impl Process {
    fn spawn(program: &str, args: &[&str], interactive: bool) -> Result<Self, AppError> {
        let path = executable(program).ok_or(AppError::NotInstalled)?;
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
        let mut process = Self {
            child,
            #[cfg(windows)]
            job: None,
        };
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
        #[cfg(windows)]
        if let Some(job) = self.job.take() {
            // Closing the job also terminates descendants after an early exit or timeout.
            let _ = unsafe { windows::Win32::Foundation::CloseHandle(job) };
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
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
