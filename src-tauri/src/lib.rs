mod antigravity;
mod api;
mod auth;
mod commands;
mod config;
mod codex;
mod codex_helper;
mod dock;
mod error;
mod gemini;
mod gemini_helper;
mod history;
mod i18n;
mod icon;
mod notify;
mod placement;
mod poller;
mod service;
mod state;
#[cfg(all(windows, feature = "microsoft-store"))]
mod store_startup;
mod theme;
mod tray;
mod update;
mod usage;
mod windows;

use std::time::{Duration, Instant};

use tauri::{Manager, WindowEvent};

use state::AppState;

const MICROSOFT_STORE_BUILD: bool = cfg!(all(windows, feature = "microsoft-store"));

/// Boot can start the app more than once (Store StartupTask, Run key, Startup-folder shortcut,
/// possibly spread over a minute or so). A second launch that soon after the first one is treated
/// as such a duplicate and stays silent; the tray menu and widget still open Settings.
const DUPLICATE_LAUNCH_GRACE: Duration = Duration::from_secs(120);

fn second_launch_opens_settings(first_instance_uptime: Duration) -> bool {
    first_instance_uptime >= DUPLICATE_LAUNCH_GRACE
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Gemini helper mode: the main app relaunched this binary to host the Google login/scrape
    // webview in a SEPARATE process (its own UI thread), so a wedged Google page cannot freeze the
    // main app. Run the bare tao+wry helper and exit without building the full app.
    if let Ok(mode) = std::env::var("SM_GEMINI_MODE") {
        // The Firefox UA used only by the Gemini helper cannot send Chromium client hints.
        // Set this process-wide WebView2 option only in that helper, never in the main process
        // or the Codex helper, which both use the normal WebView2 browser identity.
        #[cfg(windows)]
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,UserAgentClientHint \
             --disable-blink-features=AutomationControlled",
        );
        gemini_helper::run(&mode);
        return;
    }

    // Codex uses the same disposable-process pattern, but retains WebView2's normal user agent
    // and Client Hints so chatgpt.com receives a coherent Chromium browser identity.
    if let Ok(mode) = std::env::var("SM_CODEX_MODE") {
        codex_helper::run(&mode);
        return;
    }

    let started = Instant::now();
    let builder = tauri::Builder::default()
        // Register single-instance FIRST so a second launch focuses the existing app.
        .plugin(tauri_plugin_single_instance::init(move |app, _argv, _cwd| {
            if second_launch_opens_settings(started.elapsed()) {
                windows::open_settings(app);
            }
        }))
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_positioner::init());
    let builder = if MICROSOFT_STORE_BUILD {
        builder
    } else {
        builder
            .plugin(tauri_plugin_autostart::init(
                tauri_plugin_autostart::MacosLauncher::LaunchAgent,
                None,
            ))
            .plugin(tauri_plugin_updater::Builder::new().build())
    };
    builder
        .setup(|app| {
            let handle = app.handle().clone();
            // One-time: migrate the renamed Antigravity->Gemini service's persisted files
            // (session, history, window position) before anything reads them.
            config::migrate_service_rename(&handle);
            let settings = config::load(&handle);
            app.manage(AppState::new(settings));

            // Self-heal a stale autostart path. `tauri-plugin-autostart` records the launch
            // command from `current_exe()` when autostart is first enabled and never revalidates
            // it. If the exe later moves or is reinstalled elsewhere, the Run-key entry keeps
            // launching the OLD binary on every boot even after an update. (Observed: autostart
            // was enabled while an earlier build ran under a virtualized/sandboxed exe path, so a
            // reboot kept relaunching that stale old version while the real install updated fine.)
            // On startup, if autostart is enabled, re-register so the stored path is rewritten to
            // THIS process's exe (captured by the plugin at init = the real install path).
            if !MICROSOFT_STORE_BUILD {
                heal_autostart(&handle);
            }

            tray::build_tray(&handle)?;

            // Always show the desktop widget on startup (including first run, before
            // sign-in), so it is visible immediately. always_on_top defaults to true.
            windows::show_widget(&handle);

            // First-run onboarding: if there's no saved Claude session, also open Settings and
            // the claude.ai login window so the user can sign in.
            if matches!(config::read_cookie(&handle, service::CLAUDE), Ok(None)) {
                if let Some(win) = handle.get_webview_window("settings") {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
                // Defer login-window creation to the event loop: building an
                // external-URL webview during setup() fails silently on Windows, so we
                // queue it (same path as the open_login_window command, which works).
                let h = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    windows::create_login_window(&h, service::CLAUDE)
                });
            }

            // Poll immediately on start, then every refresh_interval_min.
            poller::start(&handle);
            windows::start_bounds_watchdog(&handle);

            // Microsoft Store handles updates for its own installs.
            if !MICROSOFT_STORE_BUILD {
                update::start_periodic(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::Focused(false) if window.label() == "menu" => {
                windows::note_menu_hidden(window.app_handle());
                let _ = window.hide();
            }
            // Keep a widget window (a service's own, or the docked group's) inside the union of work areas as
            // the user drags it, and whenever its page resizes it to fit new content (a style
            // switch, a cell joining the docked grid) - growing near a screen edge can push it
            // partly off. Positions are persisted when the window hides or the app exits, plus
            // right here whenever the clamp had to move it.
            WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
                if windows::is_widget_window(window.label()) =>
            {
                // Windows parks a minimizing/hiding window at (-32000,-32000); never "correct" that.
                let parked = window
                    .outer_position()
                    .map(|p| p.x <= -32000 || p.y <= -32000)
                    .unwrap_or(true);
                if !parked
                    && matches!(window.is_visible(), Ok(true))
                    && !matches!(window.is_minimized(), Ok(true))
                {
                    let app = window.app_handle();
                    if window.label() == windows::DOCK_LABEL {
                        windows::ensure_dock_on_screen(app);
                    } else if let Some(service) = windows::service_from_widget_label(window.label()) {
                        windows::ensure_widget_on_screen(app, &service);
                    }
                }
            }
            WindowEvent::CloseRequested { api, .. }
                if matches!(window.label(), "settings" | "stats" | "news" | "style") =>
            {
                api.prevent_close();
                let _ = window.hide();
            }
            // Login: hide instead of destroy so an in-flight cookies_for_url poll on the
            // UI thread cannot deadlock with webview teardown; also stop the watcher.
            WindowEvent::CloseRequested { api, .. } if window.label() == "login" => {
                api.prevent_close();
                auth::cancel_capture_watch(window.app_handle());
                let _ = window.hide();
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_usage,
            commands::refresh_now,
            commands::get_history,
            commands::get_settings,
            commands::set_settings,
            commands::set_autostart,
            commands::get_autostart,
            commands::check_for_update,
            commands::install_update,
            commands::get_update_state,
            commands::is_microsoft_store_build,
            commands::open_news_window,
            commands::get_changelog,
            commands::get_session_status,
            commands::get_services_status,
            commands::open_login_window,
            commands::capture_session,
            commands::clear_session,
            commands::open_settings_window,
            commands::open_stats_window,
            commands::open_style_window,
            windows::fit_tray_menu,
            windows::open_widget_menu,
            commands::toggle_widget,
            commands::quit_app,
            commands::set_theme,
            commands::get_effective_locale,
            commands::set_always_on_top,
            commands::set_move_lock,
            commands::set_widget_opacity,
            commands::set_widget_visible,
            commands::set_dock_config,
            commands::set_dock_always_on_top,
            commands::set_dock_move_lock,
            commands::get_dock_members,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// Rewrite the autostart Run-key path to the current executable when autostart is enabled, so a
/// stale path (from a moved/reinstalled/sandboxed exe) can't keep launching an old version on
/// boot. Only acts when already enabled, which respects a Task-Manager disable (reflected by
/// `is_enabled()`); `enable()` overwrites the stored value with the plugin's init-time
/// `current_exe()`. Release-only: in dev the current exe is a target/debug path we must not persist.
#[cfg(not(debug_assertions))]
fn heal_autostart(app: &tauri::AppHandle) {
    use tauri_plugin_autostart::ManagerExt;
    let al = app.autolaunch();
    if al.is_enabled().unwrap_or(false) {
        let _ = al.enable();
    }
}

#[cfg(debug_assertions)]
fn heal_autostart(_app: &tauri::AppHandle) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_launch_is_silent_only_during_startup() {
        assert!(!second_launch_opens_settings(Duration::from_secs(0)));
        assert!(!second_launch_opens_settings(Duration::from_secs(119)));
        assert!(second_launch_opens_settings(Duration::from_secs(120)));
    }
}
