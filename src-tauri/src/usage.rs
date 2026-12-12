//! Central place to apply a freshly fetched snapshot: cache it, record history, notify
//! the frontend, and repaint the tray. Called by refresh, capture, initial load, and the
//! background poller so behavior stays consistent.

use std::io::Write;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use time::OffsetDateTime;

use crate::api::UsageSnapshot;
use crate::error::AppError;
use crate::state::AppState;
use crate::{history, notify, tray};

/// How long a temporary query failure leaves the last good values on screen. Covers a slow CLI
/// run and the five minutes the Claude CLI waits after the usage endpoint rate-limits it.
const FAILURE_GRACE: Duration = Duration::from_secs(10 * 60);
const FAILURE_LOG: &str = "errors.log";
const FAILURE_LOG_MAX_BYTES: u64 = 256 * 1024;

/// Handle a temporary query failure: record it, and report "error" only once the last good
/// values are too old to keep showing.
pub fn fail_transient(app: &AppHandle, service: &str, error: &AppError, elapsed: Duration) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let interval = state.settings.lock().unwrap().refresh_interval_min;
    // At long refresh intervals one failure alone must not exceed the grace period.
    let grace = FAILURE_GRACE.max(Duration::from_secs(interval.saturating_mul(3 * 60)));
    let keep = keeps_last_value(
        state.last_snapshot.lock().unwrap().get(service),
        OffsetDateTime::now_utc(),
        grace,
    );
    log_failure(app, service, error, elapsed, keep);
    if !keep {
        mark_status(app, service, "error");
    }
}

fn keeps_last_value(
    previous: Option<&UsageSnapshot>,
    now: OffsetDateTime,
    grace: Duration,
) -> bool {
    previous
        .filter(|snapshot| snapshot.status == "ok")
        // Past a reset the cached percentage is known to be wrong.
        .filter(|snapshot| {
            snapshot
                .buckets
                .iter()
                .all(|bucket| history::parse_iso(&bucket.resets_at).is_none_or(|reset| reset > now))
        })
        .and_then(|snapshot| history::parse_iso(&snapshot.fetched_at))
        .is_some_and(|fetched| now - fetched <= grace)
}

/// Append one line to the failure log in the app data dir. `AppError` messages are fixed text
/// without CLI output, so no account details reach the file.
fn log_failure(app: &AppHandle, service: &str, error: &AppError, elapsed: Duration, kept: bool) {
    let Ok(dir) = app.path().app_data_dir() else {
        return;
    };
    let path = dir.join(FAILURE_LOG);
    let full = std::fs::metadata(&path).is_ok_and(|meta| meta.len() > FAILURE_LOG_MAX_BYTES);
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(!full)
        .truncate(full)
        .open(&path);
    if let Ok(mut file) = file {
        let _ = writeln!(
            file,
            "{} {service} elapsed={:.1}s kept={kept} {error}",
            crate::api::now_iso(),
            elapsed.as_secs_f32()
        );
    }
}

pub fn apply_snapshot(app: &AppHandle, snapshot: UsageSnapshot) {
    if let Some(state) = app.try_state::<AppState>() {
        state
            .last_snapshot
            .lock()
            .unwrap()
            .insert(snapshot.service_id.clone(), snapshot.clone());
        // Keep the persisted account identity (name + email) fresh so the settings
        // account panel reflects the signed-in account even after a restart. Claude's
        // identity backs the (single) settings account fields; other services carry their
        // own identity elsewhere.
        if snapshot.service_id == crate::service::CLAUDE
            && snapshot.status == "ok"
            && !snapshot.organization_name.is_empty()
        {
            let mut settings = state.settings.lock().unwrap();
            if settings.org_name != snapshot.organization_name
                || settings.account_email != snapshot.account_email
            {
                settings.org_name = snapshot.organization_name.clone();
                settings.account_email = snapshot.account_email.clone();
                let _ = crate::config::save(app, &settings);
            }
        }
    }
    history::record(app, &snapshot);
    notify::evaluate(app, &snapshot);
    let _ = app.emit("usage://updated", &snapshot);
    tray::update_tray(app);
}

/// Preserve the most recent values while exposing a temporary fetch failure or expired
/// browser session to every open view. Unlike `apply_snapshot`, this does not append an
/// artificial point to quota history or evaluate notifications.
pub fn mark_status(app: &AppHandle, service: &str, status: &str) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let snapshot = {
        let mut snapshots = state.last_snapshot.lock().unwrap();
        let snapshot = snapshots
            .entry(service.to_string())
            .or_insert_with(|| UsageSnapshot {
                service_id: service.to_string(),
                five_hour: None,
                weekly_primary: None,
                primary_key: None,
                secondary_key: None,
                buckets: Vec::new(),
                organization_name: crate::service::display_name(service).to_string(),
                account_email: String::new(),
                subscription: String::new(),
                fetched_at: crate::api::now_iso(),
                status: status.to_string(),
            });
        snapshot.status = status.to_string();
        snapshot.clone()
    };
    let _ = app.emit("usage://updated", &snapshot);
    tray::update_tray(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temporary_failures_keep_only_recent_good_values() {
        let now = history::parse_iso("2026-12-12T13:00:00Z").unwrap();
        let mut snapshot = crate::api::quota_snapshot(crate::service::CLAUDE, Vec::new());
        snapshot.fetched_at = "2026-12-12T12:50:00Z".into();
        assert!(keeps_last_value(Some(&snapshot), now, FAILURE_GRACE));
        snapshot.fetched_at = "2026-12-12T12:49:59Z".into();
        assert!(!keeps_last_value(Some(&snapshot), now, FAILURE_GRACE));
        snapshot.fetched_at = "2026-12-12T12:59:00Z".into();
        for status in ["error", "unauthorized"] {
            snapshot.status = status.into();
            assert!(!keeps_last_value(Some(&snapshot), now, FAILURE_GRACE));
        }
        assert!(!keeps_last_value(None, now, FAILURE_GRACE));

        snapshot.status = "ok".into();
        snapshot.buckets.push(crate::api::Bucket {
            key: "seven_day".into(),
            label: String::new(),
            remaining: 45,
            utilization: 55,
            resets_at: "2026-12-12T13:00:01Z".into(),
        });
        assert!(keeps_last_value(Some(&snapshot), now, FAILURE_GRACE));
        snapshot.buckets[0].resets_at = "2026-12-12T13:00:00Z".into();
        assert!(!keeps_last_value(Some(&snapshot), now, FAILURE_GRACE));
    }
}
