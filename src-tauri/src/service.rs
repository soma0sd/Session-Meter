//! Service registry, local authentication status and usage refresh.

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
pub const GROK: &str = "grok";
pub const SESSION_REFRESH_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
/// Antigravity CLI quota. The legacy `antigravity` id belonged to Gemini.
pub const ANTIGRAVITY_IDE: &str = "antigravity_ide";

/// All known service ids in display order.
#[cfg(windows)]
pub fn all() -> &'static [&'static str] {
    &[CLAUDE, CODEX, GEMINI, ANTIGRAVITY_IDE, GROK]
}
#[cfg(not(windows))]
pub fn all() -> &'static [&'static str] {
    &[CLAUDE, CODEX, GEMINI, GROK]
}

/// Human-facing service name (brand names, not localized).
pub fn display_name(id: &str) -> &'static str {
    match id {
        CLAUDE => "Claude",
        CODEX => "Codex",
        GEMINI => "Gemini",
        GROK => "Grok",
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
        Some(GROK) => GROK.to_string(),
        Some(ANTIGRAVITY_IDE) => ANTIGRAVITY_IDE.to_string(),
        _ => CLAUDE.to_string(),
    }
}

pub fn has_session(app: &AppHandle, service: &str) -> bool {
    match service {
        ANTIGRAVITY_IDE => true,
        GEMINI => stored_session(app).is_ok(),
        _ => app
            .try_state::<crate::state::AppState>()
            .is_some_and(|state| {
                state
                    .cli_sessions
                    .lock()
                    .unwrap()
                    .get(service)
                    .copied()
                    .unwrap_or(false)
            }),
    }
}

pub fn has_widget(app: &AppHandle, service: &str) -> bool {
    match service {
        CLAUDE | ANTIGRAVITY_IDE => true,
        GEMINI => has_session(app, service),
        _ => app
            .try_state::<crate::state::AppState>()
            .is_some_and(|state| {
                state
                    .last_snapshot
                    .lock()
                    .unwrap()
                    .get(service)
                    .is_some_and(|snapshot| snapshot.status != "not_installed")
            }),
    }
}

pub async fn refresh(app: &AppHandle, service: &str) -> Result<UsageSnapshot, AppError> {
    if service == GEMINI {
        return refresh_stored(app, RefreshRequest::Usage)
            .await?
            .ok_or(AppError::NoSession);
    }
    static CLAUDE_REFRESH: Mutex<()> = Mutex::const_new(());
    static CODEX_REFRESH: Mutex<()> = Mutex::const_new(());
    static GROK_REFRESH: Mutex<()> = Mutex::const_new(());
    static AGY_REFRESH: Mutex<()> = Mutex::const_new(());
    let (id, lock) = match service {
        CLAUDE => (CLAUDE, &CLAUDE_REFRESH),
        CODEX => (CODEX, &CODEX_REFRESH),
        GROK => (GROK, &GROK_REFRESH),
        ANTIGRAVITY_IDE => (ANTIGRAVITY_IDE, &AGY_REFRESH),
        _ => return Err(AppError::Other("unknown service".into())),
    };
    let _refresh = lock.lock().await;
    let was_visible = has_widget(app, service);
    let was_logged_in = has_session(app, service);
    let started = Instant::now();
    let (result, authenticated) = tokio::task::spawn_blocking(move || {
        let mut authenticated = None;
        let result = match id {
            CLAUDE => crate::claude::fetch(&mut authenticated),
            CODEX => crate::codex::fetch(&mut authenticated),
            GROK => crate::grok::fetch(),
            _ => crate::antigravity::fetch(),
        };
        match &result {
            Ok(_) => authenticated = Some(true),
            Err(AppError::Unauthorized | AppError::NotInstalled) => authenticated = Some(false),
            _ => {}
        }
        (result, authenticated)
    })
    .await
    .map_err(|_| AppError::Other("CLI worker failed".into()))?;

    if let Some(authenticated) = authenticated.filter(|_| id != ANTIGRAVITY_IDE) {
        app.state::<crate::state::AppState>()
            .cli_sessions
            .lock()
            .unwrap()
            .insert(id, authenticated);
    }
    match &result {
        Ok(snapshot) => crate::usage::apply_snapshot(app, snapshot.clone()),
        Err(AppError::Unauthorized) => crate::usage::mark_status(app, id, "unauthorized"),
        Err(AppError::NotInstalled) => crate::usage::mark_status(app, id, "not_installed"),
        Err(AppError::NotRunning) => crate::usage::mark_status(app, id, "not_running"),
        Err(error) => crate::usage::fail_transient(app, id, error, started.elapsed()),
    }
    let logged_in = has_session(app, service);
    let widget_changed = was_visible != has_widget(app, service);
    if was_logged_in != logged_in || widget_changed {
        let _ = app.emit(
            "session://changed",
            serde_json::json!({ "service": service, "logged_in": logged_in }),
        );
    }
    if widget_changed {
        let handle = app.clone();
        let _ =
            app.run_on_main_thread(move || crate::windows::reconcile_widget_visibility(&handle));
    }
    result
}

pub async fn run_cli_login(app: &AppHandle, service: &str) -> Result<(), AppError> {
    static CLAUDE_LOGIN: Mutex<()> = Mutex::const_new(());
    static CODEX_LOGIN: Mutex<()> = Mutex::const_new(());
    static GROK_LOGIN: Mutex<()> = Mutex::const_new(());
    let (program, args, lock): (_, &[&str], _) = match service {
        CLAUDE => (CLAUDE, &["auth", "login"], &CLAUDE_LOGIN),
        CODEX => (CODEX, &["login"], &CODEX_LOGIN),
        GROK => (GROK, &["login"], &GROK_LOGIN),
        _ => return Err(AppError::Other("service has no CLI login".into())),
    };
    let _login = lock
        .try_lock()
        .map_err(|_| AppError::Other("CLI login already in progress".into()))?;
    // A login may take several minutes. Usage polling uses its own lock and worker.
    let login = tokio::task::spawn_blocking(move || {
        crate::cli::run(program, args, Duration::from_secs(5 * 60))?.require_success(program)
    })
    .await
    .map_err(|_| AppError::Other("CLI login worker failed".into()))?;
    let refreshed = refresh(app, service).await;
    login?;
    match refreshed {
        Err(error @ (AppError::Unauthorized | AppError::NotInstalled)) => Err(error),
        _ => Ok(()),
    }
}

fn stored_session(app: &AppHandle) -> Result<String, AppError> {
    if app
        .try_state::<crate::state::AppState>()
        .is_some_and(|state| {
            state
                .last_snapshot
                .lock()
                .unwrap()
                .get(GEMINI)
                .is_some_and(|snapshot| snapshot.status == "unauthorized")
        })
    {
        return Err(AppError::NoSession);
    }
    // Legacy OAuth JSON cannot open the Gemini WebView2 profile.
    config::read_cookie(app, GEMINI)?
        .filter(|value| !value.trim_start().starts_with('{'))
        .ok_or(AppError::NoSession)
}

pub async fn keep_session_alive(
    app: &AppHandle,
    resumed_at: Option<Instant>,
) -> Result<(), AppError> {
    refresh_stored(app, RefreshRequest::Session { resumed_at })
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
    request: RefreshRequest,
) -> Result<Option<UsageSnapshot>, AppError> {
    static GEMINI_REFRESH: Mutex<Option<Instant>> = Mutex::const_new(None);
    let mut last_attempt = GEMINI_REFRESH.lock().await;
    if let RefreshRequest::Session { resumed_at } = request {
        if !session_refresh_due(*last_attempt, Instant::now(), resumed_at) {
            return Ok(None);
        }
    }
    let revision = config::session_revision();
    let (original, expected_revision) = {
        let _session = config::session_lock();
        (stored_session(app)?, revision.load(Ordering::Relaxed))
    };
    *last_attempt = Some(Instant::now());
    let first = crate::gemini::fetch(app).await;
    let result = confirm_rejection(first, || async {
        tokio::time::sleep(Duration::from_secs(3)).await;
        {
            let _session = config::session_lock();
            if revision.load(Ordering::Relaxed) != expected_revision
                || config::load_cookie(app, GEMINI).as_deref() != Some(original.as_str())
            {
                return Err(AppError::NoSession);
            }
        }
        *last_attempt = Some(Instant::now());
        crate::gemini::fetch(app).await
    })
    .await;

    let _session = config::session_lock();
    if revision.load(Ordering::Relaxed) != expected_revision
        || config::read_cookie(app, GEMINI)?.as_deref() != Some(original.as_str())
    {
        return Err(AppError::NoSession);
    }
    if matches!(result, Err(AppError::Unauthorized)) {
        if let Err(error) = config::invalidate_cookie(app, GEMINI) {
            eprintln!("[cg] could not fully invalidate expired Gemini session: {error}");
        }
        crate::usage::mark_status(app, GEMINI, "unauthorized");
        let _ = app.emit(
            "session://changed",
            serde_json::json!({ "service": GEMINI, "logged_in": false, "org_name": "" }),
        );
    } else if matches!(request, RefreshRequest::Usage) {
        match &result {
            Ok(snapshot) => crate::usage::apply_snapshot(app, snapshot.clone()),
            Err(_) => crate::usage::mark_status(app, GEMINI, "error"),
        }
    }
    result.map(Some)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maintenance_is_due_only_after_a_polling_gap_or_resume() {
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
        let resume = now + Duration::from_secs(5);
        let attempted = resume + Duration::from_secs(1);
        assert!(session_refresh_due(Some(now), attempted, Some(resume)));
        assert!(!session_refresh_due(
            Some(attempted),
            attempted,
            Some(resume)
        ));
    }

    #[test]
    fn gemini_rejection_must_be_repeated_before_signout() {
        tauri::async_runtime::block_on(async {
            assert_eq!(
                confirm_rejection(Err(AppError::Unauthorized), || async { Ok(42) })
                    .await
                    .unwrap(),
                42
            );
            assert!(matches!(
                confirm_rejection::<(), _>(Err(AppError::Unauthorized), || async {
                    Err(AppError::Unauthorized)
                })
                .await,
                Err(AppError::Unauthorized)
            ));
            let result =
                confirm_rejection::<(), _>(Err(AppError::Other("timeout".into())), || async {
                    panic!("a transient failure must wait for the next poll");
                })
                .await;
            assert!(matches!(result, Err(AppError::Other(_))));
        });
    }
}
