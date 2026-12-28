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
const MIN_MANUAL: Duration = Duration::from_secs(10);

#[derive(Default)]
struct Schedule {
    started: Option<Instant>,
    busy: bool,
}

impl Schedule {
    fn reserve(&mut self, now: Instant, interval: Option<Duration>) -> Option<Duration> {
        if self.busy {
            return None;
        }
        let delay = self.started.map_or(Duration::ZERO, |last| {
            interval
                .unwrap_or(MIN_MANUAL)
                .saturating_sub(now.duration_since(last))
        });
        if interval.is_some() && !delay.is_zero() {
            return None;
        }
        self.busy = true;
        self.started = Some(now + delay);
        Some(delay)
    }
}

const SESSION_CHECK_INTERVAL: Duration = Duration::from_secs(60);
const RESUME_NETWORK_DELAY: Duration = Duration::from_secs(5);
static RESUME_EVENT: LazyLock<watch::Sender<Option<Instant>>> =
    LazyLock::new(|| watch::channel(None).0);

fn interval_secs(app: &AppHandle) -> u64 {
    app.try_state::<AppState>()
        .map(|s| s.settings.lock().unwrap().refresh_interval_min)
        .unwrap_or(5)
        .max(1)
        .saturating_mul(60)
}

type Reply = Result<crate::api::UsageSnapshot, String>;

#[derive(Default)]
pub struct Slot {
    schedule: Schedule,
    waiting: Vec<tokio::sync::oneshot::Sender<Reply>>,
}

impl Slot {
    fn reserve(
        &mut self,
        now: Instant,
        interval: Option<Duration>,
        reply: Option<tokio::sync::oneshot::Sender<Reply>>,
    ) -> Option<Duration> {
        if let Some(tx) = reply {
            self.waiting.push(tx);
        }
        self.schedule.reserve(now, interval)
    }

    fn complete(&mut self, reply: Reply) {
        self.schedule.busy = false;
        for tx in self.waiting.drain(..) {
            let _ = tx.send(reply.clone());
        }
    }
}

pub async fn refresh_now(app: &AppHandle, id: &str) -> Reply {
    let (tx, rx) = tokio::sync::oneshot::channel();
    request(app, id, Some(tx));
    rx.await.map_err(|_| "usage refresh cancelled".to_owned())?
}

// Manual callers join a single scheduled or running query. The worker owns the
// query so closing a requesting window cannot interrupt other callers.
fn request(app: &AppHandle, id: &str, reply: Option<tokio::sync::oneshot::Sender<Reply>>) {
    let interval = reply
        .is_none()
        .then(|| Duration::from_secs(interval_secs(app)));
    let state = app.state::<AppState>();
    let mut slots = state.refresh_slots.lock().unwrap();
    let slot = slots.entry(id.to_owned()).or_default();
    let Some(delay) = slot.reserve(Instant::now(), interval, reply) else {
        return;
    };
    let app = app.clone();
    let id = id.to_owned();
    tauri::async_runtime::spawn(async move {
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        let state = app.state::<AppState>();
        state
            .refresh_slots
            .lock()
            .unwrap()
            .get_mut(&id)
            .unwrap()
            .schedule
            .started = Some(Instant::now());
        let handle = app.clone();
        let service_id = id.clone();
        let result =
            tauri::async_runtime::spawn(
                async move { service::refresh(&handle, &service_id).await },
            )
            .await
            .unwrap_or_else(|_| Err(AppError::Other("usage worker failed".into())));
        match &result {
            Ok(snapshot) => eprintln!("[cg] poll ok: {id}, {} buckets", snapshot.buckets.len()),
            Err(
                AppError::NoSession
                | AppError::Unauthorized
                | AppError::NotInstalled
                | AppError::NotRunning,
            ) => {}
            Err(error) => eprintln!("[cg] poll error ({id}): {error}"),
        }
        let mut slots = state.refresh_slots.lock().unwrap();
        slots
            .get_mut(&id)
            .unwrap()
            .complete(result.map_err(|error| error.to_string()));
    });
}

pub fn start(app: &AppHandle) {
    start_session_maintenance(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut last_visibility_check = None::<Instant>;
        loop {
            for &id in service::all() {
                request(&app, id, None);
            }
            if last_visibility_check
                .is_none_or(|last| last.elapsed().as_secs() >= interval_secs(&app))
            {
                last_visibility_check = Some(Instant::now());
                let a = app.clone();
                let _ =
                    app.run_on_main_thread(move || crate::windows::reconcile_widget_visibility(&a));
            }
            tokio::time::sleep(Duration::from_secs(CHECK_STEP_SECS)).await;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_requests_share_failure_and_allow_retry_at_ten_seconds() {
        let mut slot = Slot::default();
        let t = Instant::now();
        let (a, mut one) = tokio::sync::oneshot::channel();
        let (b, mut two) = tokio::sync::oneshot::channel();
        assert_eq!(
            slot.reserve(t, Some(Duration::from_secs(60)), None),
            Some(Duration::ZERO)
        );
        assert_eq!(slot.reserve(t, None, Some(a)), None);
        assert_eq!(slot.reserve(t, None, Some(b)), None);
        slot.complete(Err("timeout".into()));
        assert_eq!(one.try_recv().unwrap().unwrap_err(), "timeout");
        assert_eq!(two.try_recv().unwrap().unwrap_err(), "timeout");
        assert!(slot.waiting.is_empty());
        assert_eq!(
            slot.schedule.reserve(t + MIN_MANUAL, None),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn manual_requests_wait_once_and_restart_the_interval() {
        let mut slot = Schedule::default();
        let t = Instant::now();
        let minute = Some(Duration::from_secs(60));
        assert_eq!(slot.reserve(t, minute), Some(Duration::ZERO));
        assert_eq!(slot.reserve(t, None), None);
        slot.busy = false;
        assert_eq!(
            slot.reserve(t + Duration::from_secs(3), None),
            Some(Duration::from_secs(7))
        );
        assert_eq!(slot.reserve(t + Duration::from_secs(4), None), None);
        slot.started = Some(t + MIN_MANUAL);
        slot.busy = false;
        assert_eq!(slot.reserve(t + Duration::from_secs(60), minute), None);
        assert_eq!(
            slot.reserve(t + Duration::from_secs(70), minute),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn slow_service_does_not_block_another_or_queue_more_polls() {
        let mut slow = Schedule::default();
        let mut fast = Schedule::default();
        let t = Instant::now();
        let minute = Some(Duration::from_secs(60));
        for slot in [&mut slow, &mut fast] {
            assert_eq!(slot.reserve(t, minute), Some(Duration::ZERO));
        }
        fast.busy = false;
        let next = t + Duration::from_secs(60);
        assert_eq!(slow.reserve(next, minute), None);
        assert_eq!(fast.reserve(next, Some(Duration::from_secs(300))), None);
        assert_eq!(fast.reserve(next, minute), Some(Duration::ZERO));
    }
}
