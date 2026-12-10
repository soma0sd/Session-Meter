//! Background polling loop. Fetches usage on startup and every `refresh_interval_min`
//! minutes. The interval is re-read every few seconds so settings changes apply promptly
//! without restarting the task.

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};
use tokio::sync::watch;

use crate::error::AppError;
use crate::service;
use crate::state::AppState;

const CHECK_STEP_SECS: u64 = 5;
const SESSION_CHECK_INTERVAL: Duration = Duration::from_secs(60);
const RESUME_NETWORK_DELAY: Duration = Duration::from_secs(5);
static RESUME_EVENT: LazyLock<watch::Sender<Option<Instant>>> =
    LazyLock::new(|| watch::channel(None).0);

fn interval_secs(app: &AppHandle) -> u64 {
    app.try_state::<AppState>()
        .map(|s| s.settings.lock().unwrap().refresh_interval_min)
        .unwrap_or(5)
        .max(1)
        * 60
}

async fn poll_once(app: &AppHandle) {
    let polls: Vec<_> = service::all()
        .iter()
        .map(|&id| {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                match service::refresh(&app, id).await {
                    Ok(snapshot) => {
                        eprintln!("[cg] poll ok: {id}, {} buckets", snapshot.buckets.len())
                    }
                    Err(
                        AppError::NoSession
                        | AppError::Unauthorized
                        | AppError::NotInstalled
                        | AppError::NotRunning,
                    ) => {}
                    Err(error) => eprintln!("[cg] poll error ({id}): {error}"),
                }
            })
        })
        .collect();
    for poll in polls {
        let _ = poll.await;
    }
}
pub fn start(app: &AppHandle) {
    start_session_maintenance(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            poll_once(&app).await;
            // Re-assert the widgets' desired visibility (recovers a window that drifted
            // off-screen or got hidden). Window ops run on the main thread.
            let a = app.clone();
            let _ = app.run_on_main_thread(move || crate::windows::reconcile_widget_visibility(&a));
            let mut waited = 0u64;
            loop {
                tokio::time::sleep(Duration::from_secs(CHECK_STEP_SECS)).await;
                waited += CHECK_STEP_SECS;
                if waited >= interval_secs(&app) {
                    break;
                }
            }
        }
    });
}

fn start_session_maintenance(app: &AppHandle) {
    let mut resume = RESUME_EVENT.subscribe();
    #[cfg(windows)]
    let power_notification = match power::ResumeNotification::register() {
        Ok(notification) => Some(notification),
        Err(error) => {
            eprintln!("[cg] could not register for Windows resume notifications: {error}");
            None
        }
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        #[cfg(windows)]
        let _power_notification = power_notification;
        // The immediate startup poll already refreshes sessions. Maintenance checks later,
        // independently of the usage interval, and wakes early after sleep or hibernation.
        let first_periodic_check = Instant::now() + service::SESSION_REFRESH_INTERVAL;
        loop {
            let wait = first_periodic_check
                .saturating_duration_since(Instant::now())
                .max(SESSION_CHECK_INTERVAL);
            let resumed_at = if matches!(
                tokio::time::timeout(wait, resume.changed()).await,
                Ok(Ok(()))
            ) {
                // Give the network time to reconnect and let an already-due poll cover the wake.
                tokio::time::sleep(RESUME_NETWORK_DELAY).await;
                *resume.borrow_and_update()
            } else {
                None
            };
            match service::keep_session_alive(&app, resumed_at).await {
                Ok(()) | Err(AppError::NoSession) => {}
                Err(error) => eprintln!("[cg] Gemini session refresh error: {error}"),
            }
        }
    });
}

#[cfg(windows)]
mod power {
    use std::ffi::c_void;
    use std::time::Instant;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Power::{
        RegisterSuspendResumeNotification, UnregisterSuspendResumeNotification,
        DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, HPOWERNOTIFY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_APMRESUMEAUTOMATIC};

    pub struct ResumeNotification(HPOWERNOTIFY);

    impl ResumeNotification {
        pub fn register() -> windows::core::Result<Self> {
            let mut params = DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
                Callback: Some(on_power_event),
                Context: std::ptr::null_mut(),
            };
            // Win32 copies the callback and context from this registration structure.
            unsafe {
                RegisterSuspendResumeNotification(
                    HANDLE((&mut params as *mut DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS).cast()),
                    DEVICE_NOTIFY_CALLBACK,
                )
                .map(Self)
            }
        }
    }

    impl Drop for ResumeNotification {
        fn drop(&mut self) {
            let _ = unsafe { UnregisterSuspendResumeNotification(self.0) };
        }
    }

    unsafe extern "system" fn on_power_event(
        _: *const c_void,
        event: u32,
        _: *const c_void,
    ) -> u32 {
        // Windows also sends PBT_APMRESUMESUSPEND on user activity after this notification.
        if event == PBT_APMRESUMEAUTOMATIC {
            super::RESUME_EVENT.send_replace(Some(Instant::now()));
        }
        0
    }
}
