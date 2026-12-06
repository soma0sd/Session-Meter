//! Service registry: the usage providers this app monitors. Each
//! service has a stable id used to key session credentials, cached snapshots, history, and
//! (later) its own widget window. New call sites pass a service id; older single-service
//! callers (and frontend calls that omit the argument) default to Claude via `normalize`.

use std::future::Future;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Mutex;

use crate::api::UsageSnapshot;
use crate::config;
use crate::error::AppError;

pub const CLAUDE: &str = "claude";
pub const CODEX: &str = "codex";
pub const GEMINI: &str = "gemini";
pub const SESSION_SERVICES: [&str; 3] = [CLAUDE, CODEX, GEMINI];
pub const SESSION_REFRESH_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
/// Antigravity IDE's local quota API (see `antigravity.rs`) - unrelated to the "Antigravity"
/// name that used to refer to this app's Gemini service before the 0.4.1 rename; deliberately
/// NOT reusing that id (see `config::migrate_service_rename`'s doc comment).
pub const ANTIGRAVITY_IDE: &str = "antigravity_ide";

/// All known service ids, in display order. Antigravity IDE detection is Windows-only for
/// now (see `antigravity.rs`), so it is left out of the registry entirely on other
/// platforms rather than exposing a service nothing there can ever sign into.
#[cfg(windows)]
pub fn all() -> &'static [&'static str] {
    &[CLAUDE, CODEX, GEMINI, ANTIGRAVITY_IDE]
}
#[cfg(not(windows))]
pub fn all() -> &'static [&'static str] {
    &[CLAUDE, CODEX, GEMINI]
}

/// Human-facing service name (brand names, not localized).
pub fn display_name(id: &str) -> &'static str {
    match id {
        CLAUDE => "Claude",
        CODEX => "Codex",
        GEMINI => "Gemini",
        ANTIGRAVITY_IDE => "Antigravity",
        _ => "Unknown",
    }
}

/// Normalize an optional/foreign service id to a known one. Defaults to Claude so existing
/// single-service call sites (and frontend calls that omit the argument) keep working.
pub fn normalize(id: Option<&str>) -> String {
    match id {
        Some(GEMINI) => GEMINI.to_string(),
        Some(CODEX) => CODEX.to_string(),
        Some(ANTIGRAVITY_IDE) => ANTIGRAVITY_IDE.to_string(),
        _ => CLAUDE.to_string(),
    }
}

/// True if the service currently has a stored credential (is "logged in"). Antigravity has no
/// login at all: it is always considered "on", and whether the IDE is actually reachable right
/// now is judged fresh on every poll instead (see `antigravity::fetch` / `AppError::NotRunning`).
/// This is what makes its widget appear automatically, the same way Claude's does before sign-in.
pub fn has_session(app: &AppHandle, service: &str) -> bool {
    if service == ANTIGRAVITY_IDE {
        return true;
    }
    stored_session(app, service).is_ok()
}

fn stored_session(app: &AppHandle, service: &str) -> Result<String, AppError> {
    // Keep confirmed sign-outs in effect in this process even if the filesystem was unwritable.
    if app
        .try_state::<crate::state::AppState>()
        .and_then(|state| {
            state
                .last_snapshot
                .lock()
                .unwrap()
                .get(service)
                .map(|snapshot| snapshot.status == "unauthorized")
        })
        .unwrap_or(false)
    {
        return Err(AppError::NoSession);
    }
    // Gemini stores a WebView2 profile marker. Legacy OAuth JSON cannot open that profile.
    config::read_cookie(app, service)?
        .filter(|value| service != GEMINI || !value.trim_start().starts_with('{'))
        .ok_or(AppError::NoSession)
}

/// The services that currently have a stored credential, in display order.
pub fn logged_in(app: &AppHandle) -> Vec<String> {
    all()
        .iter()
        .filter(|id| has_session(app, id))
        .map(|s| s.to_string())
        .collect()
}

/// Refresh a stored session from either the poller or IPC. Serialize requests for the same
/// service so two requests cannot rotate the same cookie, and recheck ownership after I/O.
pub async fn refresh(
    app: &AppHandle,
    service: &str,
    client: &reqwest::Client,
) -> Result<UsageSnapshot, AppError> {
    if service == ANTIGRAVITY_IDE {
        let snapshot = crate::antigravity::fetch(app, client).await?;
        crate::usage::apply_snapshot(app, snapshot.clone());
        return Ok(snapshot);
    }
    refresh_stored(app, service, client, RefreshRequest::Usage)
        .await?
        .ok_or(AppError::NoSession)
}

pub async fn keep_session_alive(
    app: &AppHandle,
    service: &str,
    client: &reqwest::Client,
    resumed_at: Option<Instant>,
) -> Result<(), AppError> {
    refresh_stored(app, service, client, RefreshRequest::Session { resumed_at })
        .await
        .map(|_| ())
}

#[derive(Clone, Copy)]
enum RefreshRequest {
    Usage,
    Session { resumed_at: Option<Instant> },
}

fn session_refresh_due(
    last_attempt: Option<Instant>,
    now: Instant,
    resumed_at: Option<Instant>,
) -> bool {
    last_attempt.is_none_or(|last| {
        now.duration_since(last) >= SESSION_REFRESH_INTERVAL
            || resumed_at.is_some_and(|resume| last < resume)
    })
}

async fn refresh_stored(
    app: &AppHandle,
    service: &str,
    client: &reqwest::Client,
    request: RefreshRequest,
) -> Result<Option<UsageSnapshot>, AppError> {
    static CLAUDE_REFRESH: Mutex<Option<Instant>> = Mutex::const_new(None);
    static CODEX_REFRESH: Mutex<Option<Instant>> = Mutex::const_new(None);
    static GEMINI_REFRESH: Mutex<Option<Instant>> = Mutex::const_new(None);
    let mut last_attempt = match service {
        CLAUDE => CLAUDE_REFRESH.lock().await,
        CODEX => CODEX_REFRESH.lock().await,
        GEMINI => GEMINI_REFRESH.lock().await,
        other => return Err(AppError::Other(format!("unknown service: {other}"))),
    };
    if let RefreshRequest::Session { resumed_at } = request {
        if !session_refresh_due(*last_attempt, Instant::now(), resumed_at) {
            return Ok(None);
        }
    }
    let revision = config::session_revision(service);
    let (original, expected_revision) = {
        let _session = config::session_lock();
        (stored_session(app, service)?, revision.load(Ordering::Relaxed))
    };
    // Usage polls already authenticate. Count attempts, including transient failures, so
    // maintenance never adds a retry loop beside a poll that is already reaching the service.
    *last_attempt = Some(Instant::now());
    let mut cookie = original.clone();
    let first = fetch_stored(app, service, client, &mut cookie, request).await;
    let result = confirm_rejection(first, || async {
        tokio::time::sleep(Duration::from_secs(3)).await;
        {
            let _session = config::session_lock();
            if revision.load(Ordering::Relaxed) != expected_revision
                || !session_matches_expected(config::load_cookie(app, service).as_deref(), &original)
            {
                return Err(AppError::NoSession);
            }
        }
        *last_attempt = Some(Instant::now());
        fetch_stored(app, service, client, &mut cookie, request).await
    }).await;

    let _session = config::session_lock();
    if revision.load(Ordering::Relaxed) != expected_revision {
        return Err(AppError::NoSession);
    }
    let current = config::read_cookie(app, service)?;
    let applied = transition_if_session_matches(current.as_deref(), &original, || {
        if matches!(result, Err(AppError::Unauthorized)) {
            if let Err(error) = config::invalidate_cookie(app, service) {
                eprintln!("[cg] could not fully invalidate expired {service} session: {error}");
            }
            crate::usage::mark_status(app, service, "unauthorized");
            let _ = app.emit(
                "session://changed",
                serde_json::json!({ "service": service, "logged_in": false, "org_name": "" }),
            );
            return Ok(());
        }
        // A successful authentication request may rotate cookies before a later usage request fails.
        if cookie != original {
            config::save_cookie(app, service, &cookie)?;
        }
        if matches!(request, RefreshRequest::Usage) {
            match &result {
                Ok(Some(snapshot)) => crate::usage::apply_snapshot(app, snapshot.clone()),
                Err(_) => crate::usage::mark_status(app, service, "error"),
                Ok(None) => {}
            }
        }
        Ok::<(), AppError>(())
    });
    applied.ok_or(AppError::NoSession)??;
    result
}

async fn confirm_rejection<T, F: Future<Output = Result<T, AppError>>>(
    first: Result<T, AppError>,
    retry: impl FnOnce() -> F,
) -> Result<T, AppError> {
    match first {
        Err(AppError::Unauthorized) => retry().await,
        other => other,
    }
}

pub(crate) fn session_matches_expected(current: Option<&str>, expected: &str) -> bool {
    current == Some(expected)
}

pub(crate) fn transition_if_session_matches<T>(
    current: Option<&str>,
    expected: &str,
    transition: impl FnOnce() -> T,
) -> Option<T> {
    session_matches_expected(current, expected).then(transition)
}

async fn fetch_stored(
    app: &AppHandle,
    service: &str,
    client: &reqwest::Client,
    cookie: &mut String,
    request: RefreshRequest,
) -> Result<Option<UsageSnapshot>, AppError> {
    match (service, request) {
        // WebView2 handles and persists Gemini's cookies inside its existing helper profile.
        (GEMINI, _) => crate::gemini::fetch(app).await.map(Some),
        (_, RefreshRequest::Usage) => fetch_with_cookie(service, client, cookie).await.map(Some),
        (CLAUDE, RefreshRequest::Session { .. }) => crate::api::refresh_session(client, cookie)
            .await
            .map(|()| None),
        (CODEX, RefreshRequest::Session { .. }) => crate::codex::refresh_session(client, cookie)
            .await
            .map(|()| None),
        _ => Err(AppError::Other(format!("unknown service: {service}"))),
    }
}

/// Fetch a browser-session service with a not-yet-persisted cookie during login validation.
pub async fn fetch_with_cookie(
    service: &str,
    client: &reqwest::Client,
    cookie: &mut String,
) -> Result<UsageSnapshot, AppError> {
    match service {
        CLAUDE => crate::api::fetch_usage(client, cookie).await,
        CODEX => crate::codex::fetch_usage(client, cookie).await,
        other => Err(AppError::Other(format!("service has no browser login: {other}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maintenance_is_due_only_after_a_polling_gap() {
        let now = Instant::now();
        assert!(session_refresh_due(None, now, None));
        assert!(!session_refresh_due(
            Some(now),
            now + SESSION_REFRESH_INTERVAL - Duration::from_secs(1),
            None
        ));
        assert!(session_refresh_due(
            Some(now),
            now + SESSION_REFRESH_INTERVAL,
            None
        ));
    }

    #[test]
    fn resume_is_covered_by_any_attempt_since_that_resume() {
        let before = Instant::now();
        let resume = before + Duration::from_secs(5);
        let attempted = resume + Duration::from_secs(1);
        assert!(session_refresh_due(Some(before), resume, Some(resume)));
        assert!(!session_refresh_due(
            Some(attempted),
            attempted,
            Some(resume)
        ));
        assert!(!session_refresh_due(Some(attempted), attempted, None));
    }

    #[test]
    fn a_rejection_must_be_repeated_before_signout() {
        tauri::async_runtime::block_on(async {
            assert_eq!(confirm_rejection(Err(AppError::Unauthorized), || async { Ok(42) }).await.unwrap(), 42);
            assert!(matches!(
                confirm_rejection::<(), _>(Err(AppError::Unauthorized), || async {
                    Err(AppError::Http("timeout".to_string()))
                }).await,
                Err(AppError::Http(_))
            ));
            assert!(matches!(
                confirm_rejection::<(), _>(Err(AppError::Unauthorized), || async { Err(AppError::Unauthorized) }).await,
                Err(AppError::Unauthorized)
            ));
            let result = confirm_rejection::<(), _>(Err(AppError::Http("HTTP 403".to_string())), || async {
                panic!("a transient failure must wait for the next poll");
            }).await;
            assert!(matches!(result, Err(AppError::Http(_))));
        });
    }
}
