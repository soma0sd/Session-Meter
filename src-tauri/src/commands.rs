//! Tauri command handlers (IPC surface). Payloads are snake_case to match the
//! TypeScript types in `src/lib/ipc.ts`.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
#[cfg(not(all(windows, feature = "microsoft-store")))]
use tauri_plugin_autostart::ManagerExt;

use crate::api::UsageSnapshot;
use crate::auth;
use crate::config::{self, Settings};
use crate::state::AppState;
use crate::{tray, windows};

#[derive(Serialize)]
pub struct SessionStatus {
    pub logged_in: bool,
    pub org_name: String,
    pub email: String,
}

/// Per-service login status + identity, for the settings account list and the stats/style
/// windows (which show only logged-in services).
#[derive(Serialize)]
pub struct ServiceStatus {
    pub id: String,
    pub name: String,
    pub logged_in: bool,
    pub org_name: String,
    pub email: String,
    /// Plan / subscription (e.g. "Claude Ultra", "Gemini Pro"), from the last usage snapshot.
    pub subscription: String,
    /// The last snapshot's status ("ok" | "not_running" | "unauthorized" | ... ), or empty
    /// before the first poll completes. `logged_in` is meaningless for a login-less service
    /// like Antigravity (always true); this is what the Settings account row shows instead.
    pub live_status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub antigravity_source: Option<crate::api::AntigravitySource>,
}

#[tauri::command]
pub fn get_usage(state: State<'_, AppState>, service: Option<String>) -> Option<UsageSnapshot> {
    let service = crate::service::normalize(service.as_deref());
    state.last_snapshot.lock().unwrap().get(&service).cloned()
}

#[tauri::command]
pub async fn refresh_now(
    app: AppHandle,
    state: State<'_, AppState>,
    service: Option<String>,
) -> Result<UsageSnapshot, String> {
    let service = crate::service::normalize(service.as_deref());
    crate::service::refresh(&app, &service, &state.client)
        .await
        .map_err(|e| e.to_string())
}

/// Usage history within the retention window, optionally narrowed to "24h"/"7d"/"30d".
#[tauri::command]
pub async fn get_history(
    app: AppHandle,
    range: String,
    service: Option<String>,
) -> Result<Vec<crate::history::HistoryPoint>, String> {
    let service = crate::service::normalize(service.as_deref());
    let range_hours = match range.as_str() {
        "24h" => Some(24),
        "7d" => Some(7 * 24),
        "30d" => Some(30 * 24),
        _ => None,
    };
    tauri::async_runtime::spawn_blocking(move || crate::history::load(&app, &service, range_hours))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[derive(Deserialize)]
pub struct SettingsPatch {
    theme: Option<String>,
    language: Option<String>,
    refresh_interval_min: Option<u64>,
    github_auto_install_updates: Option<bool>,
    notify: Option<config::NotifySettings>,
    #[serde(default)]
    widgets: HashMap<String, WidgetConfigPatch>,
}

#[derive(Deserialize)]
struct WidgetConfigPatch {
    style: Option<String>,
    display_mode: Option<String>,
    opacity: Option<f64>,
    ui_scale: Option<f64>,
    always_on_top: Option<bool>,
}

impl SettingsPatch {
    fn apply_to(self, settings: &mut Settings) {
        if let Some(theme) = self.theme {
            settings.theme = theme;
        }
        if let Some(language) = self.language {
            settings.language = language;
        }
        if let Some(interval) = self.refresh_interval_min {
            settings.refresh_interval_min = interval;
        }
        if let Some(enabled) = self.github_auto_install_updates {
            settings.github_auto_install_updates = enabled;
        }
        if let Some(notify) = self.notify {
            settings.notify = notify;
        }
        for (service, patch) in self.widgets {
            let widget = settings.widgets.entry(service).or_default();
            if let Some(style) = patch.style {
                widget.style = style;
            }
            if let Some(mode) = patch.display_mode {
                widget.display_mode = mode;
            }
            if let Some(opacity) = patch.opacity {
                widget.opacity = opacity;
            }
            if let Some(scale) = patch.ui_scale {
                widget.ui_scale = config::normalize_ui_scale(scale);
            }
            if let Some(on) = patch.always_on_top {
                widget.always_on_top = on;
            }
        }
    }
}

/// Persist settings and apply side effects: widget always-on-top, tray repaint, and
/// theme/settings change events. (Autostart is toggled via its own command; the poll
/// interval is picked up automatically by the poller.)
#[tauri::command]
pub fn set_settings(app: AppHandle, state: State<'_, AppState>, settings: SettingsPatch) -> Result<(), String> {
    // Apply only the edited fields while holding the lock, including during persistence.
    let (prev, settings) = {
        let mut current = state.settings.lock().unwrap();
        let mut next = current.clone();
        settings.apply_to(&mut next);
        config::save(&app, &next).map_err(|e| e.to_string())?;
        let prev = std::mem::replace(&mut *current, next.clone());
        (prev, next)
    };

    for (svc, wc) in &settings.widgets {
        if wc.always_on_top != prev.widget(svc).always_on_top {
            if let Some(win) = app.get_webview_window(&crate::windows::widget_label(svc)) {
                windows::apply_layering(&win, wc.always_on_top);
            }
        }
    }

    tray::update_tray(&app);
    if settings.theme != prev.theme {
        let _ = app.emit("theme://changed", &settings.theme);
    }
    if settings.language != prev.language {
        let _ = app.emit("locale://changed", crate::i18n::effective_locale(&settings.language));
    }
    let _ = app.emit("settings://changed", &settings);
    Ok(())
}

#[tauri::command]
pub async fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    #[cfg(all(windows, feature = "microsoft-store"))]
    {
        let _ = app;
        tauri::async_runtime::spawn_blocking(move || crate::store_startup::set_enabled(enabled))
            .await
            .map_err(|error| error.to_string())?
    }
    #[cfg(not(all(windows, feature = "microsoft-store")))]
    {
        let manager = app.autolaunch();
        if enabled {
            manager.enable().map_err(|error| error.to_string())
        } else {
            manager.disable().map_err(|error| error.to_string())
        }
    }
}

#[tauri::command]
pub async fn get_autostart(app: AppHandle) -> Result<bool, String> {
    #[cfg(all(windows, feature = "microsoft-store"))]
    {
        let _ = app;
        tauri::async_runtime::spawn_blocking(crate::store_startup::is_enabled)
            .await
            .map_err(|error| error.to_string())?
    }
    #[cfg(not(all(windows, feature = "microsoft-store")))]
    app.autolaunch().is_enabled().map_err(|error| error.to_string())
}

// --- auto-update (GitHub-based) ---

/// Check the update endpoint; returns whether a newer signed release is available.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<crate::update::UpdateInfo, String> {
    if crate::MICROSOFT_STORE_BUILD {
        return Err("Updates are managed by Microsoft Store".into());
    }
    crate::update::check(&app).await
}

/// Download + install the pending update and relaunch.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    if crate::MICROSOFT_STORE_BUILD {
        return Err("Updates are managed by Microsoft Store".into());
    }
    crate::update::install(&app).await
}

/// Latest available update info (set by the startup check), for the widget + tray menu.
#[tauri::command]
pub fn get_update_state(state: State<'_, AppState>) -> Option<crate::update::UpdateInfo> {
    state.update_available.lock().unwrap().clone()
}

#[tauri::command]
pub fn is_microsoft_store_build() -> bool {
    crate::MICROSOFT_STORE_BUILD
}

/// Open the "what's new" (changelog) window.
#[tauri::command]
pub fn open_news_window(app: AppHandle) {
    windows::open_news(&app);
}

/// Fetch the changelog from the GitHub repository (raw markdown) for the given locale. The
/// news window falls back to a bundled copy when this fails (offline / repo not published).
#[tauri::command]
pub async fn get_changelog(state: State<'_, AppState>, locale: String) -> Result<String, String> {
    let file = if locale == "ko" {
        "CHANGELOG.md"
    } else {
        "CHANGELOG.en.md"
    };
    let url = format!("https://raw.githubusercontent.com/soma0sd/Session-Meter/main/{file}");
    let resp = state
        .client
        .get(&url)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status().as_u16()));
    }
    resp.text().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_session_status(
    app: AppHandle,
    state: State<'_, AppState>,
    service: Option<String>,
) -> SessionStatus {
    let service = crate::service::normalize(service.as_deref());
    let logged_in = crate::service::has_session(&app, &service);
    // Only Claude's identity is persisted in settings today; other services carry their own.
    let (org_name, email) = if service == crate::service::CLAUDE {
        let s = state.settings.lock().unwrap();
        (s.org_name.clone(), s.account_email.clone())
    } else {
        (String::new(), String::new())
    };
    SessionStatus {
        logged_in,
        org_name,
        email,
    }
}

/// Login status + identity for every known service (logged-in or not).
#[tauri::command]
pub async fn get_services_status(app: AppHandle) -> Result<Vec<ServiceStatus>, String> {
    tauri::async_runtime::spawn_blocking(move || collect_services_status(&app))
        .await
        .map_err(|error| error.to_string())
}

fn collect_services_status(app: &AppHandle) -> Vec<ServiceStatus> {
    let Some(state) = app.try_state::<AppState>() else {
        return Vec::new();
    };
    // Snapshot each service's identity + plan + live status, then drop the lock before
    // touching settings.
    let snap_info = {
        let snaps = state.last_snapshot.lock().unwrap();
        snaps
            .iter()
            .map(|(k, s)| {
                (
                    k.clone(),
                    (
                        s.organization_name.clone(),
                        s.account_email.clone(),
                        s.subscription.clone(),
                        s.status.clone(),
                        s.antigravity_source,
                    ),
                )
            })
            .collect::<std::collections::HashMap<_, _>>()
    };
    crate::service::all()
        .iter()
        .map(|&id| {
            let logged_in = crate::service::has_session(app, id);
            let (snap_org, snap_email, subscription, live_status, antigravity_source) =
                snap_info.get(id).cloned().unwrap_or_default();
            // Claude's identity is persisted in settings (captured on login). Other services
            // (Gemini) carry theirs on the snapshot: the email is best-effort from the sign-in
            // scrape, organization_name is the service label. The plan/subscription comes from the
            // snapshot for both, so the settings account row can show account + subscription.
            let (org_name, email) = if id == crate::service::CLAUDE {
                let s = state.settings.lock().unwrap();
                (s.org_name.clone(), s.account_email.clone())
            } else {
                (snap_org, snap_email)
            };
            ServiceStatus {
                id: id.to_string(),
                name: crate::service::display_name(id).to_string(),
                logged_in,
                org_name,
                email,
                subscription,
                live_status,
                antigravity_source,
            }
        })
        .collect()
}

/// Open the login window for a service. Gemini and Codex run in an isolated helper process;
/// Claude uses the shared main-process browser window. Antigravity has no login.
#[tauri::command]
pub fn open_login_window(app: AppHandle, service: Option<String>) -> Result<(), String> {
    let service = crate::service::normalize(service.as_deref());
    // Gemini and Codex sign in via a separate helper process so a wedged external page cannot
    // block the main application's shared WebView2 UI thread.
    if service == crate::service::GEMINI {
        crate::gemini::start_login(&app);
        return Ok(());
    }
    if service == crate::service::CODEX {
        crate::codex::start_login(&app);
        return Ok(());
    }
    // One browser-login capture may run at a time. Keep the visible page and its watcher intact
    // rather than re-navigating it to another provider mid-capture.
    if let Some(win) = app.get_webview_window("login") {
        if matches!(win.is_visible(), Ok(true)) {
            let _ = win.set_focus();
            return Ok(());
        }
    }
    // Claude reuses a hidden-on-close webview only after its previous watcher has been cancelled
    // by the close event.
    let app2 = app.clone();
    app.run_on_main_thread(move || windows::create_login_window(&app2, &service))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn capture_session(
    app: AppHandle,
    state: State<'_, AppState>,
    service: Option<String>,
) -> Result<SessionStatus, String> {
    let service = crate::service::normalize(service.as_deref());
    if service == crate::service::CODEX {
        return Err("Codex sign-in is captured by the isolated login helper".to_string());
    }
    let generation = state.login_capture_generation.load(std::sync::atomic::Ordering::SeqCst);
    let snapshot = auth::validate_capture(&app, &service, &state.client, generation)
        .await
        .map_err(|error| error.to_string())?;
    let org_name = snapshot.organization_name;
    let email = snapshot.account_email;
    Ok(SessionStatus {
        logged_in: true,
        org_name,
        email,
    })
}

#[tauri::command]
pub fn clear_session(
    app: AppHandle,
    _state: State<'_, AppState>,
    service: Option<String>,
) -> Result<(), String> {
    let service = crate::service::normalize(service.as_deref());
    if service == crate::service::CODEX {
        return crate::codex::clear_session(&app).map_err(|error| error.to_string());
    }
    {
        let _session = config::session_lock();
        if service == crate::service::CLAUDE {
            auth::cancel_capture_watch(&app);
        } else if service == crate::service::GEMINI {
            crate::gemini::cancel_login();
        }
        config::clear_cookie(&app, &service).map_err(|e| e.to_string())?;
        crate::usage::mark_status(&app, &service, "not_logged_in");
        let _ = app.emit(
            "session://changed",
            serde_json::json!({ "service": service, "logged_in": false, "org_name": "", "email": "" }),
        );
    }
    windows::reconcile_widget_visibility(&app);
    Ok(())
}

// --- window control ---

#[tauri::command]
pub fn open_settings_window(app: AppHandle) {
    windows::open_settings(&app);
}

#[tauri::command]
pub fn open_stats_window(app: AppHandle) {
    windows::open_stats(&app);
}

#[tauri::command]
pub fn open_style_window(app: AppHandle) {
    windows::open_style(&app);
}

#[tauri::command]
pub fn toggle_widget(app: AppHandle) {
    windows::toggle_widget(&app);
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    windows::persist_widgets_before_exit(&app);
    app.exit(0);
}

// --- widget control ---

#[tauri::command]
pub fn set_always_on_top(
    app: AppHandle,
    state: State<'_, AppState>,
    service: Option<String>,
    on: bool,
) -> Result<(), String> {
    let service = crate::service::normalize(service.as_deref());
    if let Some(win) = app.get_webview_window(&crate::windows::widget_label(&service)) {
        windows::apply_layering(&win, on);
    }
    let updated = {
        let mut settings = state.settings.lock().unwrap();
        let mut wc = settings.widget(&service);
        wc.always_on_top = on;
        settings.widgets.insert(service.clone(), wc);
        config::save(&app, &settings).map_err(|e| e.to_string())?;
        settings.clone()
    };
    // Keep an open Settings/Style window in sync when toggled from the widget.
    let _ = app.emit("settings://changed", &updated);
    Ok(())
}

#[tauri::command]
pub fn set_move_lock(
    app: AppHandle,
    state: State<'_, AppState>,
    service: Option<String>,
    locked: bool,
) -> Result<(), String> {
    let service = crate::service::normalize(service.as_deref());
    let updated = {
        let mut settings = state.settings.lock().unwrap();
        let mut wc = settings.widget(&service);
        wc.move_lock = locked;
        settings.widgets.insert(service.clone(), wc);
        config::save(&app, &settings).map_err(|e| e.to_string())?;
        settings.clone()
    };
    let _ = app.emit("settings://changed", &updated);
    Ok(())
}

#[tauri::command]
pub fn set_widget_opacity(
    app: AppHandle,
    state: State<'_, AppState>,
    service: Option<String>,
    alpha: f64,
) -> Result<(), String> {
    let service = crate::service::normalize(service.as_deref());
    let clamped = alpha.clamp(0.2, 1.0);
    let updated = {
        let mut settings = state.settings.lock().unwrap();
        let mut wc = settings.widget(&service);
        wc.opacity = clamped;
        settings.widgets.insert(service.clone(), wc);
        config::save(&app, &settings).map_err(|e| e.to_string())?;
        settings.clone()
    };
    let _ = app.emit("settings://changed", &updated);
    Ok(())
}

/// Show or hide a single service's widget from the Widget Style window. Persists the choice and
/// applies it to the live window immediately (the watchdog keeps it in sync afterward).
#[tauri::command]
pub fn set_widget_visible(
    app: AppHandle,
    service: Option<String>,
    visible: bool,
) -> Result<(), String> {
    let service = crate::service::normalize(service.as_deref());
    windows::apply_widget_visible(&app, &service, visible);
    Ok(())
}

// --- widget docking ---

/// Everything the Widget Style window's "Placement" tab can change. Deliberately excludes
/// `anchor_x`/`anchor_y`: the docked window's position is only ever written by the window
/// itself being dragged (`window.json`), so a stale anchor cached in an open settings window
/// can never be round-tripped back over a more recent drag through this command.
#[derive(Deserialize)]
pub struct DockConfigPatch {
    pub enabled: Option<bool>,
    pub layout: Option<String>,
    pub columns: Option<u32>,
    pub order: Option<Vec<String>>,
    pub opacity: Option<f64>,
    pub ui_scale: Option<f64>,
    pub always_on_top: Option<bool>,
    pub move_lock: Option<bool>,
}

impl DockConfigPatch {
    fn apply_to(self, dock: &mut config::DockConfig) {
        if let Some(enabled) = self.enabled {
            dock.enabled = enabled;
        }
        if let Some(layout) = self.layout {
            dock.layout = config::normalize_dock_layout(layout);
        }
        if let Some(columns) = self.columns {
            dock.columns = columns.clamp(1, 12);
        }
        if let Some(order) = self.order {
            dock.order = order;
        }
        if let Some(opacity) = self.opacity {
            dock.opacity = opacity.clamp(0.2, 1.0);
        }
        if let Some(scale) = self.ui_scale {
            dock.ui_scale = config::normalize_ui_scale(scale);
        }
        if let Some(always_on_top) = self.always_on_top {
            dock.always_on_top = always_on_top;
        }
        if let Some(move_lock) = self.move_lock {
            dock.move_lock = move_lock;
        }
    }
}

#[cfg(test)]
mod settings_patch_tests {
    use super::*;

    #[test]
    fn dock_patch_preserves_fields_owned_by_other_controls() {
        let mut dock = config::DockConfig {
            layout: "ring-row".to_string(),
            order: vec!["codex".to_string(), "claude".to_string()],
            ui_scale: 1.3,
            move_lock: true,
            ..Default::default()
        };
        let patch: DockConfigPatch = serde_json::from_str(r#"{"columns":4}"#).unwrap();
        patch.apply_to(&mut dock);
        assert_eq!(dock.columns, 4);
        assert_eq!(dock.layout, "ring-row");
        assert_eq!(dock.order, ["codex", "claude"]);
        assert_eq!(dock.ui_scale, 1.3);
        assert!(dock.move_lock);

        let patch: DockConfigPatch = serde_json::from_str(r#"{"layout":"spark-line","ui_scale":2}"#).unwrap();
        patch.apply_to(&mut dock);
        assert_eq!(dock.layout, "spark-line");
        assert_eq!(dock.columns, 4);
        assert_eq!(dock.order, ["codex", "claude"]);
        assert_eq!(dock.ui_scale, 1.5);
    }

    #[test]
    fn settings_patches_keep_ui_scales_and_unedited_widget_fields() {
        let mut settings = Settings::default();
        settings.dock.ui_scale = 1.45;
        settings.widgets.entry("claude".into()).or_default().move_lock = true;
        for json in [
            r#"{"widgets":{"claude":{"ui_scale":0.7}}}"#,
            r#"{"widgets":{"claude":{"opacity":0.5},"codex":{"ui_scale":1.35}}}"#,
            r#"{"theme":"dark"}"#,
        ] {
            let patch: SettingsPatch = serde_json::from_str(json).unwrap();
            patch.apply_to(&mut settings);
        }
        let claude = settings.widget("claude");
        assert_eq!(claude.ui_scale, 0.8);
        assert_eq!(claude.opacity, 0.5);
        assert!(claude.move_lock);
        assert_eq!(settings.widget("codex").ui_scale, 1.35);
        assert_eq!(settings.dock.ui_scale, 1.45);
        assert_eq!(settings.theme, "dark");
    }
}

#[tauri::command]
pub fn set_dock_config(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: DockConfigPatch,
) -> Result<(), String> {
    let (updated, membership_changed, layering_changed) = {
        let mut settings = state.settings.lock().unwrap();
        let mut next = settings.clone();
        patch.apply_to(&mut next.dock);
        let membership_changed =
            settings.dock.enabled != next.dock.enabled || settings.dock.order != next.dock.order;
        let layering_changed = settings.dock.always_on_top != next.dock.always_on_top;
        config::save(&app, &next).map_err(|e| e.to_string())?;
        *settings = next.clone();
        (next, membership_changed, layering_changed)
    };
    if layering_changed {
        if let Some(win) = app.get_webview_window(windows::DOCK_LABEL) {
            windows::apply_layering(&win, updated.dock.always_on_top);
        }
    }
    let _ = app.emit("settings://changed", &updated);
    // Turning docking on/off, or changing who is in it, moves services between their own
    // windows and the docked one. Synchronous command, so this is already the main thread.
    if membership_changed {
        windows::reconcile_widget_visibility(&app);
    }
    Ok(())
}

/// Always-on-top for the docked window, toggled from the widget itself. Mirrors
/// `set_always_on_top` for a single service's window.
#[tauri::command]
pub fn set_dock_always_on_top(app: AppHandle, state: State<'_, AppState>, on: bool) -> Result<(), String> {
    if let Some(win) = app.get_webview_window(windows::DOCK_LABEL) {
        windows::apply_layering(&win, on);
    }
    let updated = {
        let mut settings = state.settings.lock().unwrap();
        settings.dock.always_on_top = on;
        config::save(&app, &settings).map_err(|e| e.to_string())?;
        settings.clone()
    };
    let _ = app.emit("settings://changed", &updated);
    Ok(())
}

/// Move lock for the docked window, toggled from the widget itself.
#[tauri::command]
pub fn set_dock_move_lock(app: AppHandle, state: State<'_, AppState>, locked: bool) -> Result<(), String> {
    let updated = {
        let mut settings = state.settings.lock().unwrap();
        settings.dock.move_lock = locked;
        config::save(&app, &settings).map_err(|e| e.to_string())?;
        settings.clone()
    };
    let _ = app.emit("settings://changed", &updated);
    Ok(())
}

/// The services the docked window shows right now, in placement order. Pulled once when the
/// docked window mounts; it follows `dock://members` afterwards.
#[tauri::command]
pub fn get_dock_members(app: AppHandle) -> Vec<String> {
    crate::dock::current_members(&app)
}

// --- theme / locale ---

#[tauri::command]
pub fn set_theme(app: AppHandle, state: State<'_, AppState>, theme: String) {
    {
        let mut settings = state.settings.lock().unwrap();
        settings.theme = theme.clone();
        let _ = config::save(&app, &settings);
    }
    let _ = app.emit("theme://changed", &theme);
    tray::update_tray(&app);
}

/// Effective UI locale: the explicit choice, or the OS locale when automatic.
#[tauri::command]
pub fn get_effective_locale(state: State<'_, AppState>) -> String {
    let lang = state.settings.lock().unwrap().language.clone();
    crate::i18n::effective_locale(&lang).to_string()
}
