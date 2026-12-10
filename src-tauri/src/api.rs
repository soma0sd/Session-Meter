//! Shared usage snapshot types.

use serde::Serialize;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

#[derive(Serialize, Clone, Debug)]
pub struct WindowUsage {
    pub remaining: u8,
    pub utilization: u8,
    pub resets_at: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct Bucket {
    pub key: String,
    pub label: String,
    pub remaining: u8,
    pub utilization: u8,
    pub resets_at: String,
}

impl Bucket {
    pub fn window(&self) -> WindowUsage {
        WindowUsage {
            remaining: self.remaining,
            utilization: self.utilization,
            resets_at: self.resets_at.clone(),
        }
    }
}

pub fn quota_snapshot(service: &str, buckets: Vec<Bucket>) -> UsageSnapshot {
    let primary = buckets.first();
    let secondary = buckets.get(1);
    UsageSnapshot {
        service_id: service.into(),
        five_hour: primary.map(Bucket::window),
        weekly_primary: secondary.map(Bucket::window),
        primary_key: primary.map(|bucket| bucket.key.clone()),
        secondary_key: secondary.map(|bucket| bucket.key.clone()),
        buckets,
        organization_name: String::new(),
        account_email: String::new(),
        subscription: String::new(),
        fetched_at: now_iso(),
        status: "ok".into(),
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct UsageSnapshot {
    /// Service id from the registry.
    pub service_id: String,
    /// Legacy serialization field for a provider's first headline window. It is not always
    /// a 5-hour session: Codex, for example, uses it for its weekly quota.
    pub five_hour: Option<WindowUsage>,
    pub weekly_primary: Option<WindowUsage>,
    /// Bucket keys of the two headline windows the widget renders as primary/secondary.
    /// (For Claude: "five_hour" / "seven_day".) Every service fills `five_hour`/
    /// `weekly_primary` above with these two windows so the shared UI stays uniform.
    pub primary_key: Option<String>,
    pub secondary_key: Option<String>,
    pub buckets: Vec<Bucket>,
    pub organization_name: String,
    pub account_email: String,
    /// Friendly subscription label. Empty when unknown.
    pub subscription: String,
    pub fetched_at: String,
    pub status: String,
}

pub fn now_iso() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_default()
}
