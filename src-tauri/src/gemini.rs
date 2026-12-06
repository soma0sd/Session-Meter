//! Gemini usage provider (parent side).
//!
//! There is no OAuth-token API for the Gemini subscription's aggregate current/weekly usage; the
//! numbers live behind the Google web session on gemini.google.com/usage. Google also blocks
//! embedded sign-in and, worse, loading the Google login page in the app's shared WebView2 UI
//! thread freezes the whole app. So all Gemini webview work is pushed into a SEPARATE PROCESS
//! (see `gemini_helper`): the main app relaunches its own binary with `SM_GEMINI_MODE=login`
//! (interactive sign-in) or `=scrape` (hidden /usage DOM scrape), reads a single `SM_RESULT` line
//! from the child's stdout, and kills it on timeout. The main app never hosts a Gemini webview, so
//! a wedged Google page can never freeze it.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::api::{now_iso, Bucket, UsageSnapshot, WindowUsage};
use crate::error::AppError;
use crate::service::GEMINI;

// A logged-in marker stored in the (main-app) session file so `service::has_session` reports the
// service as signed in. The real Google session lives only in the helper's WebView2 profile; the
// main app never handles the raw cookie.
const LOGGED_IN_MARKER: &str = "webview-profile";

// Serializes the helper processes: login and scrape both drive a Gemini webview against the SAME
// dedicated WebView2 profile, and two of them touching that profile at once (e.g. a poll-driven
// scrape firing while the login window is open, or right as the login process tears down) risks a
// WebView2 profile-lock/contention hang. Only one helper runs at a time.
static GEMINI_BUSY: AtomicBool = AtomicBool::new(false);
static LOGIN_BUSY: AtomicBool = AtomicBool::new(false);
static LOGIN_EPOCH: AtomicU64 = AtomicU64::new(0);

/// RAII guard for `GEMINI_BUSY`; releases on drop so every early-return path clears it.
struct BusyGuard(&'static AtomicBool);
impl BusyGuard {
    /// Non-blocking: returns None if a helper is already running (caller should skip).
    fn try_acquire(flag: &'static AtomicBool) -> Option<BusyGuard> {
        if flag.swap(true, Ordering::SeqCst) {
            None
        } else {
            Some(BusyGuard(flag))
        }
    }
    /// Blocking: wait for an in-flight scrape to release the shared WebView2 profile.
    fn acquire_waiting(max: Duration) -> Option<BusyGuard> {
        let start = Instant::now();
        loop {
            if let Some(guard) = Self::try_acquire(&GEMINI_BUSY) {
                return Some(guard);
            }
            if start.elapsed() > max {
                return None;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
    }
}
impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[derive(Deserialize)]
struct ScrapeItem {
    pct: u8,
    #[serde(rename = "resetIso")]
    reset_iso: String,
}
#[derive(Deserialize)]
struct ScrapeResult {
    items: Vec<ScrapeItem>,
    #[serde(default)]
    plan: String,
    /// Google account email, best-effort from the /usage account button (may be empty).
    #[serde(default)]
    email: String,
}

/// Dedicated WebView2 user-data-folder for the helper processes, isolated from the main app's
/// profile. Login persists here so a later scrape is already signed in.
fn helper_udf(app: &AppHandle) -> std::io::Result<PathBuf> {
    let data_dir = app.path().app_data_dir().map_err(std::io::Error::other)?;
    Ok(data_dir.join("gemini_profile"))
}

/// Relaunch our own binary in a Gemini helper mode ("login" or "scrape") as a separate process.
fn spawn_helper(app: &AppHandle, mode: &str) -> std::io::Result<Child> {
    let exe = std::env::current_exe()?;
    Command::new(exe)
        .env("SM_GEMINI_MODE", mode)
        .env("SM_GEMINI_UDF", helper_udf(app)?)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
}

/// Read the child's single `SM_RESULT <payload>` line, bounded by `timeout`. Give the helper time
/// to exit normally so WebView2 can close its profile before the next scraper starts.
fn read_result(child: &mut Child, timeout: Duration) -> Option<String> {
    let stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(rest) = line.strip_prefix("SM_RESULT ") {
                let _ = tx.send(rest.to_string());
                break;
            }
        }
    });
    let payload = rx.recv_timeout(timeout).ok();
    if payload.is_some() {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(2) {
            match child.try_wait() {
                Ok(Some(_)) => return payload,
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(_) => break,
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    payload
}

fn to_window(b: &Bucket) -> WindowUsage {
    WindowUsage {
        remaining: b.remaining,
        utilization: b.utilization,
        resets_at: b.resets_at.clone(),
    }
}

/// Build a snapshot from the helper's scrape JSON (`{"items":[{pct,resetIso}...],"plan":"..."}`).
fn build_snapshot(json: &str) -> Result<UsageSnapshot, AppError> {
    let parsed: ScrapeResult =
        serde_json::from_str(json).map_err(|e| AppError::Parse(e.to_string()))?;
    let labels = ["Current usage", "Weekly limit"];
    let keys = ["current", "weekly"];
    let mut buckets = Vec::new();
    for (i, it) in parsed.items.iter().take(2).enumerate() {
        let utilization = it.pct.min(100);
        buckets.push(Bucket {
            key: keys[i].to_string(),
            label: labels[i].to_string(),
            remaining: 100u8.saturating_sub(utilization),
            utilization,
            resets_at: it.reset_iso.clone(),
        });
    }
    if buckets.is_empty() {
        return Err(AppError::Other("no usage found".to_string()));
    }
    let five_hour = buckets.first().map(to_window);
    let weekly_primary = buckets.get(1).map(to_window);
    Ok(UsageSnapshot {
        service_id: GEMINI.to_string(),
        five_hour,
        weekly_primary,
        primary_key: Some("current".to_string()),
        secondary_key: Some("weekly".to_string()),
        buckets,
        organization_name: "Gemini".to_string(),
        account_email: parsed.email.clone(),
        subscription: if parsed.plan.is_empty() {
            String::new()
        } else {
            format!("Gemini {}", parsed.plan)
        },
        fetched_at: now_iso(),
        status: "ok".to_string(),
        antigravity_source: None,
    })
}

/// Open the Gemini sign-in in a SEPARATE process. On success, mark the service signed in and kick
/// an immediate scrape so the widget populates. Runs entirely off the main thread.
pub fn start_login(app: &AppHandle) {
    let Some(login) = BusyGuard::try_acquire(&LOGIN_BUSY) else {
        return;
    };
    let epoch = {
        let _session = crate::config::session_lock();
        LOGIN_EPOCH.fetch_add(1, Ordering::SeqCst) + 1
    };
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _login = login;
        {
            let Some(_guard) = BusyGuard::acquire_waiting(Duration::from_secs(48)) else {
                eprintln!("[cg] Gemini login helper busy");
                return;
            };
            if LOGIN_EPOCH.load(Ordering::SeqCst) != epoch {
                return;
            }
            let mut child = match spawn_helper(&app, "login") {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("[cg][ag] login helper spawn error: {e}");
                    return;
                }
            };
            eprintln!("[cg][ag] login helper spawned");
            if read_result(&mut child, Duration::from_secs(295)).as_deref() != Some("LOGIN_OK") {
                return;
            }
            let _session = crate::config::session_lock();
            if LOGIN_EPOCH.load(Ordering::SeqCst) != epoch {
                return;
            }
            if let Err(error) = crate::config::save_cookie(&app, GEMINI, LOGGED_IN_MARKER) {
                eprintln!("[cg] could not save Gemini session: {error}");
                return;
            }
            crate::usage::mark_status(&app, GEMINI, "ok");
            let _ = app.emit(
                "session://changed",
                serde_json::json!({ "service": GEMINI, "logged_in": true, "org_name": "Gemini", "email": "" }),
            );
        }
        tauri::async_runtime::spawn(async move {
            if let Some(client) = app.try_state::<crate::state::AppState>().map(|s| s.client.clone()) {
                let _ = crate::service::refresh(&app, GEMINI, &client).await;
            }
        });
    });
}

pub fn cancel_login() {
    LOGIN_EPOCH.fetch_add(1, Ordering::SeqCst);
}

/// Scrape /usage in a separate process. The caller checks the stored profile marker.
pub async fn fetch(app: &AppHandle) -> Result<UsageSnapshot, AppError> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Skip this scrape if a login window or another scrape is already driving the profile.
        let _guard = match BusyGuard::try_acquire(&GEMINI_BUSY) {
            Some(g) => g,
            None => return Err(AppError::Other("gemini helper busy".to_string())),
        };
        let mut child =
            spawn_helper(&app, "scrape").map_err(|e| AppError::Other(e.to_string()))?;
        match read_result(&mut child, Duration::from_secs(45)) {
            Some(payload) => match payload.as_str() {
                "LOGIN" => Err(AppError::Unauthorized),
                "TIMEOUT" | "CLOSED" => {
                    Err(AppError::Other("gemini usage scrape timed out".to_string()))
                }
                json => build_snapshot(json),
            },
            None => Err(AppError::Other("gemini scrape helper no result".to_string())),
        }
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}
