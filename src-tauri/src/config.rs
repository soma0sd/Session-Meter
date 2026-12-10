//! Atomic settings persistence and the Gemini WebView2 session marker.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::error::AppError;

// Persisted with direct atomic file writes (write a temp file, then rename over the target)
// so a hard process exit during an update install can never leave a half-written or
// truncated file. The widget position lives in its OWN file so the frequently-written
// position never shares a file with (and so can never clobber) the settings.
const SETTINGS_FILE: &str = "settings.json";
const WINDOW_FILE: &str = "window.json";

// Keep the legacy filenames so migration can find the old files.
fn session_file(service: &str) -> String {
    if service == "claude" {
        "session.dat".to_string()
    } else {
        format!("session.{service}.dat")
    }
}

/// A durable sign-out marker written when a provider rejects a stored browser session.  It
/// remains even if Windows temporarily prevents deleting the encrypted cookie file, so the
/// next app launch cannot mistake that stale file for a logged-in account.  A successful new
/// browser login removes the marker only after its replacement cookie has been written.
fn invalid_session_file(service: &str) -> String {
    if service == "claude" {
        "session.invalid".to_string()
    } else {
        format!("session.{service}.invalid")
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct NotifySettings {
    pub enabled: bool,
    /// Alert when a non-weekly primary window's used% reaches this.
    pub session_threshold: u8,
    /// Alert when the weekly window's used% reaches this.
    pub weekly_threshold: u8,
    pub on_reset: bool,
}

impl Default for NotifySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            session_threshold: 80,
            weekly_threshold: 80,
            on_reset: true,
        }
    }
}

/// Per-service widget appearance + behavior. Stored per service id in `Settings::widgets`,
/// configured from the "Widget style" window.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct WidgetConfig {
    pub style: String,        // style catalog id, e.g. "focus-slim-detailed"
    pub display_mode: String, // remaining | used (the widget's number display mode)
    pub opacity: f64,
    #[serde(deserialize_with = "deserialize_ui_scale")]
    pub ui_scale: f64,
    pub always_on_top: bool,
    pub move_lock: bool,
    pub visible: bool, // desired widget visibility (a watchdog keeps the window in sync)
    /// Unused since the Antigravity widget began showing both model groups at once. Kept so an
    /// existing settings.json still round-trips.
    pub headline_group: String,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            style: "focus-slim-detailed".to_string(),
            display_mode: "remaining".to_string(),
            opacity: 0.9,
            ui_scale: 1.0,
            always_on_top: true,
            move_lock: false,
            visible: true,
            headline_group: "gemini".to_string(),
        }
    }
}

/// Widget docking: the docked services are drawn as cells of one shared window (see
/// `dock.rs`). The group window has appearance/behavior settings of its own - `opacity`, `ui_scale`,
/// `always_on_top`, `move_lock` - because it is one window, not the per-service ones the
/// members carry for their own windows. `anchor_x`/`anchor_y` (the group window's position)
/// are NOT serialized here in practice - `load`/`save` overlay them from `window.json` (see
/// `save_dock_anchor`/`load_dock_anchor`) so a drag never rewrites the whole settings file.
/// They stay on this struct so callers have one place to read the full config from.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct DockConfig {
    pub enabled: bool,
    #[serde(deserialize_with = "deserialize_dock_layout")]
    pub layout: String,
    pub columns: u32,
    /// Service ids in placement order.
    pub order: Vec<String>,
    pub opacity: f64,
    #[serde(deserialize_with = "deserialize_ui_scale")]
    pub ui_scale: f64,
    pub always_on_top: bool,
    pub move_lock: bool,
    pub anchor_x: i32,
    pub anchor_y: i32,
}

impl Default for DockConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            layout: "grid".to_string(),
            columns: 2,
            order: Vec::new(),
            opacity: 0.9,
            ui_scale: 1.0,
            always_on_top: true,
            move_lock: false,
            anchor_x: 0,
            anchor_y: 0,
        }
    }
}

pub fn normalize_dock_layout(layout: String) -> String {
    match layout.as_str() {
        "grid" | "stack-mini" | "ring-row" | "spark-line" => layout,
        _ => DockConfig::default().layout,
    }
}

pub fn normalize_ui_scale(scale: f64) -> f64 {
    if scale.is_finite() {
        scale.clamp(0.8, 1.5)
    } else {
        1.0
    }
}

fn deserialize_ui_scale<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    f64::deserialize(d).map(normalize_ui_scale)
}

fn deserialize_dock_layout<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    String::deserialize(d).map(normalize_dock_layout)
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub theme: String,    // light | dark | system
    pub language: String, // "auto" or a supported locale
    pub refresh_interval_min: u64,
    pub github_auto_install_updates: bool,
    /// Per-service widget config, keyed by service id ("claude", "gemini", ...).
    pub widgets: HashMap<String, WidgetConfig>,
    pub notify: NotifySettings,
    pub history_retention_days: u32,
    pub org_name: String,
    pub account_email: String,
    pub dock: DockConfig,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            language: "auto".to_string(),
            refresh_interval_min: 5,
            github_auto_install_updates: false,
            widgets: HashMap::new(),
            notify: NotifySettings::default(),
            history_retention_days: 30,
            org_name: String::new(),
            account_email: String::new(),
            dock: DockConfig::default(),
        }
    }
}

impl Settings {
    /// The widget config for a service, falling back to defaults when unset.
    pub fn widget(&self, service: &str) -> WidgetConfig {
        self.widgets.get(service).cloned().unwrap_or_default()
    }
}

fn data_dir(app: &AppHandle) -> Option<PathBuf> {
    // Settings/window state live in the app data dir alongside the session and history.
    // Debug and release builds share it (there is no longer a per-run reset), so a dev run
    // sees and keeps the same settings as the installed app instead of appearing to reset.
    app.path().app_data_dir().ok()
}

/// Atomically write JSON to `path`: serialize to a sibling temp file, then rename over the
/// target. `fs::rename` replaces the destination in a single step (MoveFileEx on Windows),
/// so a crash or hard process exit leaves either the old or the new complete file, never a
/// half-written one.
fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), AppError> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| AppError::Other(e.to_string()))?;
    write_atomic(path, &bytes)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    use std::io::{ErrorKind, Write};

    let result = (|| -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let (tmp, mut file) = loop {
            let seq = SEQ.fetch_add(1, Ordering::Relaxed);
            let tmp = path.with_extension(format!("tmp-{}-{seq}", std::process::id()));
            match fs::OpenOptions::new().write(true).create_new(true).open(&tmp) {
                Ok(file) => break (tmp, file),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        };
        let written = file.write_all(bytes).and_then(|()| file.sync_all());
        drop(file);
        let published = written.and_then(|()| fs::rename(&tmp, path));
        if published.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        published
    })();
    result.map_err(|e| AppError::Other(e.to_string()))
}

fn read_json_file<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

pub fn load(app: &AppHandle) -> Settings {
    let Some(dir) = data_dir(app) else {
        return Settings::default();
    };
    let path = dir.join(SETTINGS_FILE);
    let Ok(bytes) = fs::read(&path) else {
        return Settings::default(); // no file yet -> first run
    };
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Settings::default();
    }
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        // Not valid JSON (e.g. a truncated write): keep a copy for recovery instead of
        // silently replacing it with defaults, which the next save would overwrite for good.
        backup_corrupt(&path, &dir);
        return Settings::default();
    };
    // Current format is the flat Settings object; also accept (and migrate the widget
    // position out of) the legacy shape { "settings": {..}, "widget_pos": {..} }.
    let legacy = v.get("settings").filter(|x| x.is_object()).cloned();
    let was_legacy = legacy.is_some();
    if was_legacy {
        migrate_widget_pos(app, &dir, &v);
    }
    let source = legacy.unwrap_or(v);
    match serde_json::from_value::<Settings>(source.clone()) {
        Ok(mut s) => {
            let seeded = migrate_widgets(&mut s, &source);
            let restyled = migrate_removed_styles(&mut s);
            let seeded = seeded || restyled;
            // Rewrite the file once when it was a pre-0.4 shape (nested settings, or flat widget
            // fields with no `widgets` map): otherwise the widget config is re-derived from the
            // legacy fields on every launch/update instead of being saved, so a user's later
            // style/interval change (or a stale multi-window save) appears to reset. Persisting
            // the upgraded settings locks the current format in.
            if was_legacy || seeded {
                let _ = save(app, &s);
            }
            // The dock anchor lives in window.json (churns every drag frame, like the widget
            // positions), not settings.json: overlay it over whatever `dock.anchor_*` this file
            // happened to carry so a group drag never needs to rewrite the whole settings file.
            if let Some((x, y)) = load_dock_anchor(app) {
                s.dock.anchor_x = x;
                s.dock.anchor_y = y;
            }
            s
        }
        Err(_) => {
            // Valid JSON but the wrong shape (e.g. a hand-edit with a mistyped field): back
            // it up rather than silently discarding the user's settings.
            backup_corrupt(&path, &dir);
            Settings::default()
        }
    }
}

/// One-time upgrade: seed the Claude widget config from the pre-0.4 flat widget fields (or
/// defaults) so the widget keeps its style/opacity/visibility across the multi-service update.
fn migrate_widgets(settings: &mut Settings, source: &serde_json::Value) -> bool {
    if !settings.widgets.is_empty() {
        return false;
    }
    let mut wc = WidgetConfig::default();
    if let Some(x) = source.get("widget_style").and_then(|x| x.as_str()) {
        wc.style = x.to_string();
    } else if let Some(x) = source.get("widget_layout").and_then(|x| x.as_str()) {
        // Even older builds stored a detailed/compact layout; map it onto a Focus & Slim style.
        wc.style = if x == "compact" {
            "focus-slim-compact".to_string()
        } else {
            "focus-slim-detailed".to_string()
        };
    }
    if let Some(x) = source.get("tray_display").and_then(|x| x.as_str()) {
        wc.display_mode = x.to_string();
    }
    if let Some(x) = source.get("widget_opacity").and_then(|x| x.as_f64()) {
        wc.opacity = x;
    }
    if let Some(x) = source.get("always_on_top").and_then(|x| x.as_bool()) {
        wc.always_on_top = x;
    }
    if let Some(x) = source.get("move_lock").and_then(|x| x.as_bool()) {
        wc.move_lock = x;
    }
    if let Some(x) = source.get("widget_visible").and_then(|x| x.as_bool()) {
        wc.visible = x;
    }
    settings.widgets.insert("claude".to_string(), wc);
    true
}

/// Widget style ids the app currently ships (mirrors `catalog` in `src/lib/widgetStyles/types.ts`).
const STYLE_IDS: &[&str] = &[
    "focus-slim-detailed",
    "focus-slim-compact",
    "dual-semi-arc-detailed",
    "dual-semi-arc-compact",
    "vertical-pillars-compact",
    "hex-rings-detailed",
    "hex-rings-compact",
    "inline-chip-compact",
    "twin-bars-compact",
    "ring-dot-compact",
    "number-only-compact",
    "battery-line-compact",
    "tick-row-compact",
    "spark-line-detailed",
    "spark-line-compact",
];

/// Styles removed from the catalog, as (old id prefix, replacement id prefix). The variant suffix
/// (`detailed` / `compact`) carries over. Add a row whenever a style is dropped, so an update never
/// leaves a saved choice pointing at a style that no longer exists.
const REMOVED_STYLE_PREFIXES: &[(&str, &str)] = &[
    ("concentric-rings-", "hex-rings-"),
    ("vertical-pillars-detailed", "vertical-pillars-compact"),
    ("segment-battery-", "battery-line-"),
    ("icon-line-", "battery-line-"),
];

/// The replacement for a saved style id that is no longer in the catalog, or `None` when the id is
/// still valid. A listed removal maps to its successor; any other unknown id falls back to
/// Focus & Slim in the same variant.
fn replacement_style(id: &str) -> Option<String> {
    if STYLE_IDS.contains(&id) {
        return None;
    }
    for (old, new) in REMOVED_STYLE_PREFIXES {
        if let Some(variant) = id.strip_prefix(old) {
            let mapped = format!("{new}{variant}");
            if STYLE_IDS.contains(&mapped.as_str()) {
                return Some(mapped);
            }
        }
    }
    Some(if id.ends_with("-compact") {
        "focus-slim-compact".to_string()
    } else {
        "focus-slim-detailed".to_string()
    })
}

/// Rewrites every saved widget style that no longer exists to its replacement, so the choice keeps
/// its variant (detailed/compact) instead of silently falling back to the default.
fn migrate_removed_styles(settings: &mut Settings) -> bool {
    let mut changed = false;
    for wc in settings.widgets.values_mut() {
        if let Some(next) = replacement_style(&wc.style) {
            wc.style = next;
            changed = true;
        }
    }
    changed
}

fn backup_corrupt(path: &Path, dir: &Path) {
    let _ = fs::rename(path, dir.join("settings.corrupt.json"));
}

/// One-time upgrade: carry the widget position from the pre-0.3.0 combined settings.json
/// into the new window.json when it has not been written yet, so the widget keeps its place
/// instead of jumping back to the default corner after the update.
fn migrate_widget_pos(app: &AppHandle, dir: &Path, v: &serde_json::Value) {
    if dir.join(WINDOW_FILE).exists() {
        return;
    }
    if let (Some(x), Some(y)) = (
        v.pointer("/widget_pos/x").and_then(serde_json::Value::as_i64),
        v.pointer("/widget_pos/y").and_then(serde_json::Value::as_i64),
    ) {
        save_widget_pos(app, "claude", x as i32, y as i32);
    }
}

pub fn save(app: &AppHandle, settings: &Settings) -> Result<(), AppError> {
    let dir = data_dir(app).ok_or_else(|| AppError::Other("no app data dir".to_string()))?;
    write_json_atomic(&dir.join(SETTINGS_FILE), settings)
}

// --- widget position, per service (its own file, so churn never rewrites settings.json) ---

pub fn load_widget_pos(app: &AppHandle, service: &str) -> Option<(i32, i32)> {
    let v: serde_json::Value = read_json_file(&data_dir(app)?.join(WINDOW_FILE))?;
    widget_pos_from_value(&v, service)
}

fn widget_pos_from_value(v: &serde_json::Value, service: &str) -> Option<(i32, i32)> {
    // New shape: { "claude": {x,y}, ... }. Legacy shape (pre-0.4): a bare { x, y } == Claude.
    let legacy = if service == "claude" && v.get("x").is_some() {
        Some(v)
    } else {
        None
    };
    let node = v.get(service).or(legacy)?;
    let x = node.get("x")?.as_i64()? as i32;
    let y = node.get("y")?.as_i64()? as i32;
    Some((x, y))
}

pub fn save_widget_pos(app: &AppHandle, service: &str, x: i32, y: i32) {
    let Some(dir) = data_dir(app) else {
        return;
    };
    let path = dir.join(WINDOW_FILE);
    let mut v = read_json_file::<serde_json::Value>(&path).unwrap_or_else(|| serde_json::json!({}));
    if !v.is_object() {
        v = serde_json::json!({});
    }
    v[service] = serde_json::json!({ "x": x, "y": y });
    let _ = write_json_atomic(&path, &v);
}

// --- dock group anchor (its own key in window.json, same rationale as widget positions:
// a group drag updates this every frame, and it must never share a file with settings.json) ---

/// Reserved key: cannot collide with a service id (service ids never contain "__").
const DOCK_ANCHOR_KEY: &str = "__dock__";

pub fn load_dock_anchor(app: &AppHandle) -> Option<(i32, i32)> {
    let v: serde_json::Value = read_json_file(&data_dir(app)?.join(WINDOW_FILE))?;
    let node = v.get(DOCK_ANCHOR_KEY)?;
    let x = node.get("x")?.as_i64()? as i32;
    let y = node.get("y")?.as_i64()? as i32;
    Some((x, y))
}

pub fn save_dock_anchor(app: &AppHandle, x: i32, y: i32) {
    let Some(dir) = data_dir(app) else {
        return;
    };
    let path = dir.join(WINDOW_FILE);
    let mut v = read_json_file::<serde_json::Value>(&path).unwrap_or_else(|| serde_json::json!({}));
    if !v.is_object() {
        v = serde_json::json!({});
    }
    v[DOCK_ANCHOR_KEY] = serde_json::json!({ "x": x, "y": y });
    let _ = write_json_atomic(&path, &v);
}

// --- one-time service rename migration (Antigravity -> Gemini, 0.4.1) ---

/// Carry an upgrading user's Antigravity data over to the new `gemini` service id so they keep
/// their session, history, widget position, and widget settings after the rename. Each step is
/// idempotent (acts only when the old artifact exists and the new one does not / is absent), so
/// running it on every startup is safe. Call before settings/window state are loaded.
pub fn migrate_service_rename(app: &AppHandle) {
    let Some(dir) = data_dir(app) else {
        return;
    };
    // Session credential + usage history: plain per-service file renames.
    rename_if_needed(
        &dir.join("session.antigravity.dat"),
        &dir.join("session.gemini.dat"),
    );
    rename_if_needed(
        &dir.join("history.antigravity.jsonl"),
        &dir.join("history.gemini.jsonl"),
    );
    // Widget position: top-level service key inside window.json.
    let wpath = dir.join(WINDOW_FILE);
    if let Some(mut v) = read_json_file::<serde_json::Value>(&wpath) {
        let changed = v
            .as_object_mut()
            .map(|o| move_map_key(o, "antigravity", "gemini"))
            .unwrap_or(false);
        if changed {
            let _ = write_json_atomic(&wpath, &v);
        }
    }
    // Widget settings: widgets.antigravity -> widgets.gemini inside settings.json.
    let spath = dir.join(SETTINGS_FILE);
    if let Some(mut v) = read_json_file::<serde_json::Value>(&spath) {
        let changed = v
            .get_mut("widgets")
            .and_then(|w| w.as_object_mut())
            .map(|w| move_map_key(w, "antigravity", "gemini"))
            .unwrap_or(false);
        if changed {
            let _ = write_json_atomic(&spath, &v);
        }
    }
}

/// Remove only app-managed artifacts left by the retired browser sessions.
pub fn migrate_cli_sessions(app: &AppHandle) {
    if let Some(dir) = data_dir(app) {
        remove_legacy_session_files(&dir);
    }
    if let Ok(entries) = fs::read_dir(std::env::temp_dir()) {
        for entry in entries.flatten() {
            if entry.file_name().to_str().is_some_and(is_codex_helper_profile) {
                remove_legacy_profile(&entry.path());
            }
        }
    }
}

fn remove_legacy_session_files(dir: &Path) {
    for service in [crate::service::CLAUDE, crate::service::CODEX, crate::service::GROK] {
        let session = session_file(service);
        for name in [format!("{session}.invalid"), session, invalid_session_file(service)] {
            let _ = remove_file_if_exists(&dir.join(name));
        }
    }
    remove_legacy_profile(&dir.join("grok_profile"));
}

fn is_codex_helper_profile(name: &str) -> bool {
    name.strip_prefix("sessionmeter-codex-login-")
        .and_then(|suffix| suffix.split_once('-'))
        .is_some_and(|(pid, nonce)| pid.parse::<u32>().is_ok() && nonce.parse::<u128>().is_ok())
}

fn remove_legacy_profile(path: &Path) {
    // Do not traverse symlinks or junctions in a temporary directory.
    if fs::symlink_metadata(path).is_ok_and(|meta| {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
            if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return false;
            }
        }
        meta.file_type().is_dir()
    }) {
        let _ = fs::remove_dir_all(path);
    }
}

fn rename_if_needed(from: &Path, to: &Path) {
    if from.exists() && !to.exists() {
        let _ = fs::rename(from, to);
    }
}

/// Move the value under `old` to `new` in a JSON object, only when `old` is present and `new`
/// is not. Returns whether anything changed.
fn move_map_key(obj: &mut serde_json::Map<String, serde_json::Value>, old: &str, new: &str) -> bool {
    if obj.contains_key(old) && !obj.contains_key(new) {
        if let Some(val) = obj.remove(old) {
            obj.insert(new.to_string(), val);
            return true;
        }
    }
    false
}

// --- session credential (per service; user-scoped file; DPAPI-encrypted on Windows) ---

/// Serialize session file and status changes with login, logout and completed refreshes.
pub fn session_lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|error| error.into_inner())
}

/// Track Gemini sign-ins even when the marker bytes are identical.
pub fn session_revision() -> &'static AtomicU64 {
    static GEMINI: AtomicU64 = AtomicU64::new(0);
    &GEMINI
}

fn session_path(app: &AppHandle, service: &str) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|d| d.join(session_file(service)))
}

fn invalid_session_path(app: &AppHandle, service: &str) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|d| d.join(invalid_session_file(service)))
}

fn remove_file_if_exists(path: &Path) -> Result<(), AppError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(AppError::Other(error.to_string())),
    }
}

fn clear_invalid_session_marker(app: &AppHandle, service: &str) -> Result<(), AppError> {
    let path = invalid_session_path(app, service)
        .ok_or_else(|| AppError::Other("no app data dir".to_string()))?;
    remove_file_if_exists(&path)
}

pub fn save_cookie(app: &AppHandle, service: &str, cookie: &str) -> Result<(), AppError> {
    let path =
        session_path(app, service).ok_or_else(|| AppError::Other("no app data dir".to_string()))?;
    let bytes = encrypt_secret(cookie.as_bytes())?;
    write_atomic(&path, &bytes)?;
    session_revision().fetch_add(1, Ordering::Relaxed);
    // Do this last: an interruption while storing the new cookie remains fail-closed because
    // `load_cookie` keeps honoring the invalid-session marker until the replacement is complete.
    clear_invalid_session_marker(app, service)
}

pub fn load_cookie(app: &AppHandle, service: &str) -> Option<String> {
    read_cookie(app, service).ok().flatten()
}

pub fn read_cookie(app: &AppHandle, service: &str) -> Result<Option<String>, AppError> {
    let marker = invalid_session_path(app, service)
        .ok_or_else(|| AppError::Other("no app data dir".to_string()))?;
    if marker.try_exists().map_err(|e| AppError::Other(e.to_string()))? {
        return Ok(None);
    }
    let path = session_path(app, service)
        .ok_or_else(|| AppError::Other("no app data dir".to_string()))?;
    read_session_file(&path)
}

fn read_session_file(path: &Path) -> Result<Option<String>, AppError> {
    let raw = match fs::read(path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(AppError::Other(error.to_string())),
    };
    // A read/decryption failure must leave the credential available for the next attempt.
    let invalid = || AppError::Other("could not decrypt stored session".to_string());
    if raw.is_empty() {
        return Err(invalid());
    }
    let plain = decrypt_secret(&raw).ok_or_else(invalid)?;
    String::from_utf8(plain)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(Some)
        .ok_or_else(invalid)
}

pub fn clear_cookie(app: &AppHandle, service: &str) -> Result<(), AppError> {
    let path =
        session_path(app, service).ok_or_else(|| AppError::Other("no app data dir".to_string()))?;
    remove_file_if_exists(&path)?;
    session_revision().fetch_add(1, Ordering::Relaxed);
    Ok(())
}

fn write_invalid_session_marker(app: &AppHandle, service: &str) -> Result<(), AppError> {
    let marker = invalid_session_path(app, service)
        .ok_or_else(|| AppError::Other("no app data dir".to_string()))?;
    if let Some(parent) = marker.parent() {
        fs::create_dir_all(parent).map_err(|e| AppError::Other(e.to_string()))?;
    }
    fs::write(marker, b"").map_err(|e| AppError::Other(e.to_string()))
}

/// Mark a rejected browser session unusable before attempting to delete it.  This protects the
/// next launch from an expired cookie even if a virus scanner or another process holds the
/// credential file open during the deletion attempt.
pub fn invalidate_cookie(app: &AppHandle, service: &str) -> Result<(), AppError> {
    let marker_result = write_invalid_session_marker(app, service);
    let clear_result = clear_cookie(app, service);
    match (marker_result, clear_result) {
        (Ok(()), Ok(())) | (Err(_), Ok(())) => Ok(()),
        // The marker is durable even though deleting the obsolete encrypted blob failed.
        // Return the cleanup error for diagnostics while `load_cookie` remains fail-closed.
        (Ok(()), Err(error)) => Err(error),
        (Err(marker_error), Err(clear_error)) => Err(AppError::Other(format!(
            "could not invalidate session ({marker_error}); could not remove credential ({clear_error})"
        ))),
    }
}

/// Encrypt the session secret for at-rest storage. Windows: DPAPI (per-user scope);
/// other platforms: passthrough (the file stays a user-scoped plaintext file).
#[cfg(windows)]
fn encrypt_secret(plain: &[u8]) -> Result<Vec<u8>, AppError> {
    dpapi::protect(plain).ok_or_else(|| AppError::Other("DPAPI encrypt failed".to_string()))
}
#[cfg(not(windows))]
fn encrypt_secret(plain: &[u8]) -> Result<Vec<u8>, AppError> {
    Ok(plain.to_vec())
}

/// Decrypt a stored session secret; None means the blob is not valid for this user.
#[cfg(windows)]
fn decrypt_secret(raw: &[u8]) -> Option<Vec<u8>> {
    dpapi::unprotect(raw)
}
#[cfg(not(windows))]
fn decrypt_secret(raw: &[u8]) -> Option<Vec<u8>> {
    Some(raw.to_vec())
}

/// Windows DPAPI (per-user data protection) for the session secret at rest.
/// `CryptProtectData`/`CryptUnprotectData` bind the ciphertext to the current user
/// account, so another user (or an offline disk / backup) cannot decrypt it.
#[cfg(windows)]
mod dpapi {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    fn in_blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        }
    }

    /// Copy a DPAPI-allocated output blob into an owned Vec, then free it with LocalFree.
    ///
    /// # Safety
    /// `out` must be an output blob from a successful CryptProtectData/CryptUnprotectData call.
    unsafe fn take_out(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as *mut core::ffi::c_void)));
        bytes
    }

    /// Encrypt `plain` with DPAPI, per-user scope (no CRYPTPROTECT_LOCAL_MACHINE).
    pub fn protect(plain: &[u8]) -> Option<Vec<u8>> {
        let input = in_blob(plain);
        let mut out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        unsafe {
            CryptProtectData(&input, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
            Some(take_out(out))
        }
    }

    /// Decrypt a DPAPI blob. Returns None if it was not encrypted by this user.
    pub fn unprotect(cipher: &[u8]) -> Option<Vec<u8>> {
        let input = in_blob(cipher);
        let mut out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        unsafe {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
            Some(take_out(out))
        }
    }
}

#[cfg(test)]
mod settings_tests {
    use super::*;

    // A real pre-0.4 (0.3.x) settings.json: flat widget fields, NO `widgets` map.
    const LEGACY: &str = r#"{
      "theme":"system","language":"auto","widget_opacity":0.7,"refresh_interval_min":5,
      "always_on_top":true,"move_lock":false,"tray_display":"remaining","widget_layout":"compact",
      "widget_visible":true,
      "notify":{"enabled":true,"session_threshold":80,"weekly_threshold":80,"on_reset":true},
      "history_retention_days":30,"org_name":"n","account_email":"e"
    }"#;

    // Mimics config::load's parse + migrate (without the AppHandle-bound file IO).
    fn parse_and_migrate(s: &str) -> Settings {
        let v: serde_json::Value = serde_json::from_str(s).expect("valid json");
        let mut set: Settings = serde_json::from_value(v.clone()).expect("parses as Settings");
        migrate_widgets(&mut set, &v);
        set
    }

    #[test]
    fn legacy_seeds_widget_and_keeps_interval() {
        let s = parse_and_migrate(LEGACY);
        assert_eq!(s.refresh_interval_min, 5, "interval kept from legacy");
        let w = s.widgets.get("claude").expect("claude widget seeded");
        assert_eq!(w.style, "focus-slim-compact", "widget_layout=compact -> focus-slim-compact");
        assert!((w.opacity - 0.7).abs() < 1e-9, "opacity carried from legacy");
    }

    #[test]
    fn legacy_json_yields_default_dock() {
        // A pre-0.5 settings.json has no "dock" key at all; #[serde(default)] must fill it in.
        let s = parse_and_migrate(LEGACY);
        assert!(!s.dock.enabled, "dock defaults to disabled");
        assert_eq!(s.dock.columns, 2, "dock defaults to 2 columns");
        assert!(s.dock.order.is_empty(), "dock defaults to an empty order");
        assert!((s.dock.opacity - 0.9).abs() < 1e-9, "dock window defaults to 90% opacity");
        assert!(s.dock.always_on_top, "dock window defaults to always on top");
        assert!(!s.dock.move_lock, "dock window defaults to movable");
    }

    #[test]
    fn ui_scale_defaults_and_clamps_on_load() {
        let s: Settings = serde_json::from_str(
            r#"{"widgets":{"claude":{},"codex":{"ui_scale":0.5}},"dock":{"ui_scale":2}}"#,
        ).unwrap();
        assert_eq!(s.widget("claude").ui_scale, 1.0);
        assert_eq!(s.widget("codex").ui_scale, 0.8);
        assert_eq!(s.dock.ui_scale, 1.5);
        assert_eq!(serde_json::from_str::<DockConfig>("{}").unwrap().ui_scale, 1.0);
        assert_eq!(normalize_ui_scale(f64::NAN), 1.0);
        assert_eq!(normalize_ui_scale(f64::INFINITY), 1.0);
    }

    #[test]
    fn existing_dock_defaults_to_grid() {
        let s = parse_and_migrate(r#"{"dock":{"enabled":true,"columns":3,"order":["codex"]}}"#);
        assert_eq!(s.dock.layout, "grid");
        assert!(s.dock.enabled);
        assert_eq!(s.dock.columns, 3);
        assert_eq!(s.dock.order, ["codex"]);
    }

    #[test]
    fn dock_deserialization_normalizes_unknown_layout_and_ignores_removed_header_key() {
        for (layout, expected) in [
            ("grid", "grid"),
            ("stack-mini", "stack-mini"),
            ("ring-row", "ring-row"),
            ("spark-line", "spark-line"),
            ("unknown", "grid"),
        ] {
            let s = parse_and_migrate(&format!(
                r#"{{"dock":{{"layout":"{layout}","show_header":false}}}}"#
            ));
            assert_eq!(s.dock.layout, expected);
            }
    }

    #[test]
    fn session_files_stay_service_scoped() {
        assert_eq!(session_file(crate::service::CLAUDE), "session.dat");
        assert_eq!(session_file(crate::service::CODEX), "session.codex.dat");
        assert_eq!(session_file(crate::service::GEMINI), "session.gemini.dat");
        assert_eq!(session_file(crate::service::GROK), "session.grok.dat");
        assert_eq!(invalid_session_file(crate::service::CLAUDE), "session.invalid");
        assert_eq!(invalid_session_file(crate::service::CODEX), "session.codex.invalid");
        assert_eq!(invalid_session_file(crate::service::GEMINI), "session.gemini.invalid");
        assert_eq!(invalid_session_file(crate::service::GROK), "session.grok.invalid");
    }

    #[test]
    fn cli_migration_removes_only_retired_session_artifacts() {
        let root = std::env::temp_dir().join(format!("sessionmeter-migration-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let obsolete = ["session.dat", "session.codex.dat", "session.grok.dat", "session.invalid",
            "session.dat.invalid", "session.codex.invalid", "session.grok.invalid"];
        let retained = ["session.gemini.dat", "session.gemini.invalid", "settings.json", "history.grok.jsonl"];
        for name in obsolete.into_iter().chain(retained) {
            fs::write(root.join(name), b"fixture").unwrap();
        }
        let profile = root.join("grok_profile");
        fs::create_dir(&profile).unwrap();
        fs::write(profile.join("profile-fixture"), b"fixture").unwrap();
        remove_legacy_session_files(&root);
        remove_legacy_session_files(&root);
        assert!(!profile.exists());
        assert!(obsolete.into_iter().all(|name| !root.join(name).exists()));
        for name in retained {
            let path = root.join(name);
            assert_eq!(fs::read(&path).unwrap(), b"fixture");
            fs::remove_file(path).unwrap();
        }
        fs::remove_dir(&root).unwrap();
        assert!(is_codex_helper_profile("sessionmeter-codex-login-160-1796896246000000000"));
        assert!(!is_codex_helper_profile("sessionmeter-codex-login-archive"));
    }

    #[test]
    fn session_cleanup_ignores_missing_file_but_reports_real_failure() {
        let root = std::env::temp_dir().join(format!(
            "sessionmeter-config-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock after unix epoch")
                .as_nanos()
        ));
        fs::create_dir_all(&root).expect("test directory");
        assert!(remove_file_if_exists(&root.join("missing.dat")).is_ok());
        assert!(remove_file_if_exists(&root).is_err());
        fs::remove_dir_all(root).expect("test cleanup");
    }

    #[cfg(windows)]
    #[test]
    fn session_atomic_write_preserves_previous_file_and_failed_decryption_is_read_only() {
        use std::os::windows::fs::OpenOptionsExt;

        let root = std::env::temp_dir().join(format!("sessionmeter-session-test-{}", std::process::id()));
        let path = root.join("session.dat");
        assert!(read_session_file(&path).unwrap().is_none());
        let original = b"old encrypted bytes";
        write_atomic(&path, original).unwrap();
        let locked = fs::OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
        let replacement = b"new encrypted bytes";
        assert!(write_atomic(&path, replacement).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        drop(locked);
        write_atomic(&path, replacement).unwrap();
        assert_eq!(fs::read(&path).unwrap(), replacement);

        assert!(read_session_file(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), replacement);
        fs::remove_file(path).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn codex_widget_and_position_keys_are_independent() {
        let mut settings = Settings::default();
        let mut codex_widget = settings.widget(crate::service::CODEX);
        codex_widget.style = "hex-rings-detailed".to_string();
        settings
            .widgets
            .insert(crate::service::CODEX.to_string(), codex_widget);
        assert_eq!(settings.widget(crate::service::CODEX).style, "hex-rings-detailed");
        assert_eq!(settings.widget(crate::service::CLAUDE).style, "focus-slim-detailed");

        let positions = serde_json::json!({
            "claude": { "x": 10, "y": 20 },
            "codex": { "x": 30, "y": 40 }
        });
        assert_eq!(widget_pos_from_value(&positions, crate::service::CLAUDE), Some((10, 20)));
        assert_eq!(widget_pos_from_value(&positions, crate::service::CODEX), Some((30, 40)));
    }

    #[test]
    fn user_change_round_trips() {
        // Load legacy, apply a user change, save (serialize), reload.
        let mut s = parse_and_migrate(LEGACY);
        assert!(!s.github_auto_install_updates, "existing installs must opt in");
        s.github_auto_install_updates = true;
        let mut w = s.widget("claude");
        w.style = "hex-rings-detailed".to_string();
        s.widgets.insert("claude".to_string(), w);
        s.refresh_interval_min = 1;
        let bytes = serde_json::to_vec_pretty(&s).unwrap();
        let s2 = parse_and_migrate(std::str::from_utf8(&bytes).unwrap());
        assert!(s2.github_auto_install_updates, "the opt-in must survive a restart");
        assert_eq!(s2.refresh_interval_min, 1, "interval must persist across save/load");
        assert_eq!(
            s2.widgets.get("claude").unwrap().style,
            "hex-rings-detailed",
            "style must persist across save/load"
        );
    }

    #[test]
    fn removed_concentric_styles_map_to_hex_rings() {
        let mut s = Settings::default();
        for (svc, old) in [
            ("claude", "concentric-rings-compact"),
            ("codex", "concentric-rings-detailed"),
            ("gemini", "spark-line-compact"),
        ] {
            let mut w = s.widget(svc);
            w.style = old.to_string();
            s.widgets.insert(svc.to_string(), w);
        }
        assert!(migrate_removed_styles(&mut s));
        assert_eq!(s.widgets["claude"].style, "hex-rings-compact");
        assert_eq!(s.widgets["codex"].style, "hex-rings-detailed");
        assert_eq!(s.widgets["gemini"].style, "spark-line-compact");
        assert!(!migrate_removed_styles(&mut s), "second pass is a no-op");
    }

    #[test]
    fn removed_battery_and_icon_line_styles_map_to_battery_line() {
        let mut s = parse_and_migrate(
            r#"{"widgets":{"claude":{"style":"segment-battery-compact"},"codex":{"style":"icon-line-compact"}}}"#,
        );
        assert!(!STYLE_IDS.contains(&"segment-battery-compact"));
        assert!(!STYLE_IDS.contains(&"icon-line-compact"));
        assert!(migrate_removed_styles(&mut s));
        assert_eq!(s.widgets["claude"].style, "battery-line-compact");
        assert_eq!(s.widgets["codex"].style, "battery-line-compact");
        assert!(!migrate_removed_styles(&mut s));
    }

    #[test]
    fn removed_pillars_detailed_maps_to_pillars_compact() {
        assert_eq!(
            replacement_style("vertical-pillars-detailed").as_deref(),
            Some("vertical-pillars-compact")
        );
    }

    #[test]
    fn unknown_styles_fall_back_to_focus_slim_in_same_variant() {
        assert_eq!(replacement_style("future-style-compact").as_deref(), Some("focus-slim-compact"));
        assert_eq!(replacement_style("future-style-detailed").as_deref(), Some("focus-slim-detailed"));
        assert_eq!(replacement_style("").as_deref(), Some("focus-slim-detailed"));
        for id in STYLE_IDS {
            assert_eq!(replacement_style(id), None, "{id} is current");
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    /// DPAPI must actually round-trip at runtime (not just compile): encrypt then
    /// decrypt recovers the secret, ciphertext differs from plaintext, and a
    /// non-DPAPI blob fails gracefully (None) instead of panicking.
    #[test]
    fn dpapi_roundtrip() {
        let secret = b"sessionKey=sk-live-abc123; cf_clearance=xyz; activitySessionId=1";
        let enc = super::dpapi::protect(secret).expect("DPAPI protect should succeed");
        assert_ne!(enc.as_slice(), &secret[..], "ciphertext must differ from plaintext");
        let dec = super::dpapi::unprotect(&enc).expect("DPAPI unprotect should succeed");
        assert_eq!(dec.as_slice(), &secret[..], "round-trip must recover the secret");
        assert!(
            super::dpapi::unprotect(b"not a valid dpapi blob").is_none(),
            "a non-DPAPI blob must decrypt to None, not panic",
        );
    }
}
