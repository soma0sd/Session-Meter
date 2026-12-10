//! Grok subscription usage from the local CLI.

use serde_json::Value;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::api::{quota_snapshot, Bucket, UsageSnapshot};
use crate::cli::{self, QUERY_TIMEOUT};
use crate::error::AppError;
use crate::service::GROK;

pub fn fetch() -> Result<UsageSnapshot, AppError> {
    let output = cli::run(GROK, &["usage", "--json"], QUERY_TIMEOUT)?;
    output.require_success(GROK)?;
    parse_usage(&cli::decode(&output.stdout, GROK)?)
}

fn parse_usage(raw: &Value) -> Result<UsageSnapshot, AppError> {
    let used = raw["usedPercent"]
        .as_f64()
        .filter(|used| (0.0..=100.0).contains(used))
        .ok_or_else(|| AppError::Parse("Grok usage percentage missing or invalid".into()))?;
    // A failure in ancillary data can leave the primary usage percentage intact.
    let utilization = used.round() as u8;
    let bucket = Bucket {
        key: "grok-usage".into(),
        label: "Grok usage".into(),
        remaining: 100 - utilization,
        utilization,
        resets_at: raw["resetsAt"]
            .as_str()
            .filter(|reset| OffsetDateTime::parse(reset, &Rfc3339).is_ok())
            .unwrap_or_default()
            .into(),
    };
    let mut snapshot = quota_snapshot(GROK, vec![bucket]);
    snapshot.subscription = raw["plan"].as_str().unwrap_or_default().into();
    Ok(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_subscription_usage() {
        let snapshot = parse_usage(&json!({"status":"ok","plan":"Free","period":null,"usedPercent":9.0,"resetsAt":"2027-01-09T17:51:58Z","payAsYouGo":{"mode":"disabled"},"partialFailure":null})).unwrap();
        assert_eq!(snapshot.primary_key.as_deref(), Some("grok-usage"));
        assert_eq!(snapshot.five_hour.unwrap().remaining, 91);
        assert_eq!(snapshot.buckets[0].label, "Grok usage");
        assert_eq!(snapshot.buckets[0].resets_at, "2027-01-09T17:51:58Z");
        assert_eq!(snapshot.subscription, "Free");
    }

    #[test]
    fn keeps_usage_when_ancillary_data_fails() {
        let snapshot = parse_usage(&json!({"status":"ok","usedPercent":8,"partialFailure":{"message":"payAsYouGo unavailable"}})).unwrap();
        assert_eq!(snapshot.buckets[0].remaining, 92);
    }

    #[test]
    fn rejects_missing_percentage() {
        assert!(matches!(
            parse_usage(&json!({"status":"ok","usedPercent":null})),
            Err(AppError::Parse(_))
        ));
    }

    #[test]
    #[ignore]
    fn live_grok_cli() {
        cli::print_buckets(&fetch().expect("Grok CLI query"));
    }
}
