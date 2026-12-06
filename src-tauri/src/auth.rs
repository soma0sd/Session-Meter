//! Session capture from embedded browser-login webviews.
//!
//! The `sessionKey` cookie is httpOnly, so it can't be read from page JS; we read it
//! from the webview's cookie store instead. `cookies_for_url` is blocking and can
//! deadlock if called on the main/UI thread on Windows, so callers must run this on a
//! blocking thread (this fn is async and offloads via `spawn_blocking`).

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, CONTENT_TYPE, SET_COOKIE};
use tauri::{AppHandle, Emitter, Manager};

use crate::error::AppError;
use crate::state::AppState;

pub fn is_browser_challenge(code: u16, headers: &HeaderMap) -> bool {
    headers
        .get("cf-mitigated")
        .is_some_and(|value| value == "challenge")
        || (matches!(code, 401 | 403)
            && headers
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .is_some_and(|value| value.to_ascii_lowercase().starts_with("text/html")))
}

/// The persisted header is shared across API paths. Only merge same-host cookies scoped to `/`.
pub fn merge_response_cookies(header: &mut String, response: &HeaderMap, host: &str) {
    let mut pairs: Vec<String> = header
        .split(';')
        .map(str::trim)
        .filter(|pair| !pair.is_empty())
        .map(str::to_owned)
        .collect();
    let mut changed = false;
    for cookie in response
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|value| wry::cookie::Cookie::parse(value.to_str().ok()?).ok())
    {
        if cookie.path() != Some("/") || cookie.domain().is_some_and(|domain| domain != host) {
            continue;
        }
        let expired = match cookie.max_age() {
            Some(age) => !age.is_positive(),
            None => cookie.expires_datetime().is_some_and(|date| date <= time::OffsetDateTime::now_utc()),
        };
        let name = cookie.name();
        let value = cookie.value();
        if name.is_empty() || name.contains([';', '=', '\r', '\n']) || value.contains([';', '\r', '\n']) {
            continue;
        }
        changed = true;
        pairs.retain(|pair| pair.split_once('=').is_none_or(|(key, _)| key.trim() != name));
        if !expired && !value.is_empty() {
            pairs.push(format!("{name}={value}"));
        }
    }
    if changed && !pairs.is_empty() {
        *header = pairs.join("; ");
    }
}

fn cookie_origin(service: &str) -> Result<url::Url, AppError> {
    let origin = match service {
        crate::service::CLAUDE => "https://claude.ai",
        crate::service::CODEX => "https://chatgpt.com",
        other => return Err(AppError::Other(format!("service has no browser session: {other}"))),
    };
    origin
        .parse()
        .map_err(|e: url::ParseError| AppError::Other(e.to_string()))
}

/// Collect all cookies for a browser-login service and build a `Cookie:` header string.
/// Claude's httpOnly `sessionKey` remains an early guard; Codex is validated by a quota
/// fetch below because ChatGPT can change the name of its authenticated browser cookie.
pub async fn capture_cookie(app: &AppHandle, service: &str) -> Result<String, AppError> {
    let win = app
        .get_webview_window("login")
        .ok_or_else(|| AppError::Other("login window is not open".to_string()))?;
    let url = cookie_origin(service)?;

    // Bound the (blocking, UI-thread-bound) cookie read so a hung/blank login webview
    // cannot stall the watcher indefinitely.
    let read = tauri::async_runtime::spawn_blocking(move || win.cookies_for_url(url));
    let cookies = tokio::time::timeout(Duration::from_secs(2), read)
        .await
        .map_err(|_| AppError::Other("cookie read timed out".to_string()))?
        .map_err(|e| AppError::Other(e.to_string()))?
        .map_err(|e| AppError::Other(e.to_string()))?;

    let has_candidate = if service == crate::service::CLAUDE {
        cookies
            .iter()
            .any(|c| c.name() == "sessionKey" && !c.value().is_empty())
    } else {
        cookies.iter().any(|c| !c.value().is_empty())
    };
    if !has_candidate {
        return Err(AppError::NoSession);
    }

    let header = cookies
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect::<Vec<_>>()
        .join("; ");
    Ok(header)
}

/// Watch the open login window for a valid browser session (Rust-driven, so it works
/// regardless of which UI opened the window). On success: validate, persist to the
/// session file, apply the snapshot, notify the frontend, and close the login window.
pub fn spawn_capture_watch(app: AppHandle, service: String) -> Option<u64> {
    let generation = {
        let state = app.try_state::<AppState>()?;
        let generation = state
            .login_capture_generation
            .fetch_add(1, Ordering::SeqCst)
            + 1;
        state.login_watching.store(true, Ordering::SeqCst);
        generation
    };
    tauri::async_runtime::spawn(async move {
        let started = Instant::now();
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            // Cancelled: the user closed the login window (which hides + clears this flag).
            // Stop before touching the webview so cookies_for_url can't race its teardown.
            if !capture_is_current(&app, generation) {
                eprintln!("[cg] login capture cancelled");
                break;
            }
            if app.get_webview_window("login").is_none() {
                eprintln!("[cg] login window closed before capture");
                break;
            }
            if started.elapsed() > Duration::from_secs(1800) {
                eprintln!("[cg] login capture timed out");
                break;
            }
            let Some(client) = app.try_state::<AppState>().map(|s| s.client.clone()) else {
                break;
            };
            match validate_capture(&app, &service, &client, generation).await {
                Ok(_) => break,
                Err(AppError::NoSession) => {}
                Err(error) => eprintln!("[cg] login capture ({service}): {error}"),
            }
        }
        if let Some(st) = app.try_state::<AppState>() {
            if st.login_capture_generation.load(Ordering::SeqCst) == generation {
                st.login_watching.store(false, Ordering::SeqCst);
            }
        }
    });
    Some(generation)
}

pub async fn validate_capture(
    app: &AppHandle,
    service: &str,
    client: &reqwest::Client,
    generation: u64,
) -> Result<crate::api::UsageSnapshot, AppError> {
    static CAPTURE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _capture = CAPTURE.lock().await;
    if !capture_is_current(app, generation) {
        return Err(AppError::NoSession);
    }
    let mut cookie = capture_cookie(app, service).await?;
    let snapshot = crate::service::fetch_with_cookie(service, client, &mut cookie).await?;
    {
        let _session = crate::config::session_lock();
        if !capture_is_current(app, generation) {
            return Err(AppError::NoSession);
        }
        crate::config::save_cookie(app, service, &cookie)?;
        cancel_capture_watch(app);
        crate::usage::apply_snapshot(app, snapshot.clone());
        let _ = app.emit(
            "session://changed",
            serde_json::json!({
                "service": service,
                "logged_in": true,
                "org_name": &snapshot.organization_name,
                "email": &snapshot.account_email
            }),
        );
    }
    let app_for_windows = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::windows::reconcile_widget_visibility(&app_for_windows);
    });
    if let Some(win) = app.get_webview_window("login") {
        let _ = win.close();
    }
    Ok(snapshot)
}

/// Invalidate the active browser-login watcher before hiding or reusing the shared webview.
pub fn cancel_capture_watch(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.login_watching.store(false, Ordering::SeqCst);
        state.login_capture_generation.fetch_add(1, Ordering::SeqCst);
    }
}

/// Whether a watcher or blank-page guard still belongs to the current shared login webview.
pub fn capture_is_current(app: &AppHandle, generation: u64) -> bool {
    app.try_state::<AppState>()
        .map(|state| {
            state.login_watching.load(Ordering::SeqCst)
                && state.login_capture_generation.load(Ordering::SeqCst) == generation
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_cookies_rotate_without_discarding_other_cookies() {
        let mut cookie = "sessionKey=old; activitySessionId=keep; cf_clearance=old".to_string();
        let mut headers = HeaderMap::new();
        for value in [
            "sessionKey=new; Path=/; Domain=.claude.ai; Secure; HttpOnly",
            "cf_clearance=expired; Path=/; Max-Age=0",
            "sessionKey=wrong; Path=/; Domain=example.com",
            "sessionKey=wrong; Path=/settings",
            "bad value",
        ] {
            headers.append(SET_COOKIE, value.parse().unwrap());
        }
        merge_response_cookies(&mut cookie, &headers, "claude.ai");
        assert_eq!(cookie, "activitySessionId=keep; sessionKey=new");
    }

    #[test]
    fn response_cookies_replace_codex_session_chunks() {
        let mut cookie = "__Secure-next-auth.session-token=old; other=value".to_string();
        let mut headers = HeaderMap::new();
        for value in [
            "__Secure-next-auth.session-token=old; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT",
            "__Secure-next-auth.session-token.0=new-a; Path=/",
            "__Secure-next-auth.session-token.1=new-b; Path=/",
        ] {
            headers.append(SET_COOKIE, value.parse().unwrap());
        }
        merge_response_cookies(&mut cookie, &headers, "chatgpt.com");
        assert_eq!(cookie, "other=value; __Secure-next-auth.session-token.0=new-a; __Secure-next-auth.session-token.1=new-b");
    }
}
