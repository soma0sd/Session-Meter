use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::Mutex;

use tauri::tray::TrayIcon;

use crate::api::UsageSnapshot;
use crate::config::Settings;
use crate::notify::NotifyState;

/// Shared application state managed by Tauri.
pub struct AppState {
    pub refresh_slots: Mutex<HashMap<String, crate::poller::Slot>>,
    pub news_client: reqwest::Client,
    pub cli_sessions: Mutex<HashMap<&'static str, bool>>,
    pub settings: Mutex<Settings>,
    /// Latest usage snapshot per service id (keyed by `UsageSnapshot::service_id`).
    pub last_snapshot: Mutex<HashMap<String, UsageSnapshot>>,
    pub tray: Mutex<Option<TrayIcon>>,
    /// Generation counter to disambiguate a single click from a double click.
    pub click_gen: AtomicU64,
    /// Epoch millis of the last tray double-click. On Windows a double-click emits
    /// Click, DoubleClick, Click; this lets a scheduled single-click suppress itself when
    /// it resolves just after a double-click (otherwise the widget toggles on stats open).
    pub last_double_ms: AtomicU64,
    pub tray_menu: Mutex<crate::windows::TrayMenu>,
    pub notify_state: Mutex<NotifyState>,
    /// Latest available update (version + notes), set by the startup update check.
    pub update_available: Mutex<Option<crate::update::UpdateInfo>>,
    /// Serialize manual installs with the periodic automatic install.
    pub update_install: tokio::sync::Mutex<()>,
    /// The services the docked widget window shows right now, in placement order, as last
    /// broadcast with `dock://members` (see `dock::sync`). Kept so an unchanged recompute -
    /// every poll cycle re-runs it - does not leak out as a redundant event.
    pub dock_members: Mutex<Vec<String>>,
}

impl AppState {
    pub fn new(settings: Settings) -> Self {
        Self {
            refresh_slots: Mutex::new(HashMap::new()),
            news_client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .connect_timeout(std::time::Duration::from_secs(10))
                .build()
                .unwrap_or_default(),
            cli_sessions: Mutex::new(HashMap::new()),
            settings: Mutex::new(settings),
            last_snapshot: Mutex::new(HashMap::new()),
            tray: Mutex::new(None),
            click_gen: AtomicU64::new(0),
            last_double_ms: AtomicU64::new(0),
            tray_menu: Mutex::new(crate::windows::TrayMenu::default()),
            notify_state: Mutex::new(NotifyState::default()),
            update_available: Mutex::new(None),
            update_install: tokio::sync::Mutex::new(()),
            dock_members: Mutex::new(Vec::new()),
        }
    }
}
