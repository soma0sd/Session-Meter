//! Antigravity quota from the local agy CLI.

use serde_json::Value;

use crate::api::{quota_snapshot, Bucket, UsageSnapshot};
use crate::cli::{self, QUERY_TIMEOUT};
use crate::error::AppError;
use crate::service::ANTIGRAVITY_IDE;
fn bucket_sort_key(key: &str) -> u8 {
    match key {
        "gemini-5h" => 0,
        "gemini-weekly" => 1,
        "3p-5h" => 2,
        "3p-weekly" => 3,
        "gemini-argon-wtu-weekly" => 4,
        _ => 99,
    }
}

fn humanize(key: &str) -> String {
    match key {
        "gemini-5h" => "Gemini 5-hour".to_string(),
        "gemini-weekly" => "Gemini weekly".to_string(),
        "3p-5h" => "Claude/GPT 5-hour".to_string(),
        "3p-weekly" => "Claude/GPT weekly".to_string(),
        "gemini-argon-wtu-weekly" => "Gemini 4 Argon weekly".to_string(),
        other => other.replace('-', " "),
    }
}

fn parse_snapshot(raw: &Value) -> Result<UsageSnapshot, AppError> {
    let groups = raw
        .pointer("/command/data/groups")
        .and_then(Value::as_array)
        .ok_or(AppError::NotRunning)?;
    let mut buckets = Vec::new();
    for group in groups {
        let Some(items) = group["buckets"].as_array() else {
            continue;
        };
        for item in items {
            let Some(key) = item["id"].as_str().filter(|key| !key.is_empty()) else {
                continue;
            };
            let Some(fraction) = item["remaining_fraction"].as_f64() else {
                continue;
            };
            let remaining = (fraction.clamp(0.0, 1.0) * 100.0).round() as u8;
            buckets.push(Bucket {
                key: key.into(),
                label: humanize(key),
                remaining,
                utilization: 100 - remaining,
                resets_at: item["reset_time"].as_str().unwrap_or_default().into(),
            });
        }
    }
    if buckets.is_empty() {
        return Err(AppError::NotRunning);
    }
    buckets.sort_by_key(|bucket| bucket_sort_key(&bucket.key));

    // Keep the Gemini group as the recorded headline for consistent history.
    let mut snapshot = quota_snapshot(ANTIGRAVITY_IDE, buckets);
    snapshot.five_hour = snapshot
        .buckets
        .iter()
        .find(|b| b.key == "gemini-5h")
        .map(Bucket::window);
    snapshot.weekly_primary = snapshot
        .buckets
        .iter()
        .find(|b| b.key == "gemini-weekly")
        .map(Bucket::window);
    snapshot.primary_key = Some("gemini-5h".into());
    snapshot.secondary_key = Some("gemini-weekly".into());
    Ok(snapshot)
}

pub fn fetch() -> Result<UsageSnapshot, AppError> {
    let output = cli::run(
        "agy",
        &["-p", "/usage", "--output-format", "json"],
        QUERY_TIMEOUT,
    )
    .map_err(|_| AppError::NotRunning)?;
    output
        .require_success("agy")
        .map_err(|_| AppError::NotRunning)?;
    parse_snapshot(&cli::decode(&output.stdout, "agy").map_err(|_| AppError::NotRunning)?)
}
#[cfg(test)]
mod tests {
    use super::*;

    // Trimmed from a real `agy -p "/usage" --output-format json` reply (agy 1.4.7): snake_case
    // fields, `id` instead of `bucketId`, no `displayName`.
    const AGY_USAGE: &str = r#"{"command":{"name":"usage","data":{"groups":[
      {"name":"Gemini 4 Argon","buckets":[{"id":"gemini-argon-wtu-weekly","name":"Gemini 4 Argon Weekly Limit","window":"weekly","remaining_fraction":0.9927,"reset_time":"2026-11-02T02:55:24Z"}]},
      {"name":"Claude and GPT models","buckets":[
        {"id":"3p-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":1,"reset_time":"2026-10-28T07:24:17Z"},
        {"id":"3p-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":1,"reset_time":"2026-11-04T02:24:17Z"}]},
      {"name":"Gemini Models","buckets":[
        {"id":"gemini-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.9872,"reset_time":"2026-11-02T01:56:50Z"},
        {"id":"gemini-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":0.9744,"reset_time":"2026-10-28T06:48:19Z"}]}
    ]}}}"#;

    #[test]
    fn parses_agy_usage_payload() {
        let v: Value = serde_json::from_str(AGY_USAGE).unwrap();
        let snap = parse_snapshot(&v).unwrap();
        let keys: Vec<&str> = snap.buckets.iter().map(|b| b.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "gemini-5h",
                "gemini-weekly",
                "3p-5h",
                "3p-weekly",
                "gemini-argon-wtu-weekly"
            ]
        );
        let five = snap.five_hour.expect("gemini 5h headline");
        assert_eq!(five.remaining, 97);
        assert_eq!(five.resets_at, "2026-10-28T06:48:19Z");
        assert_eq!(snap.primary_key.as_deref(), Some("gemini-5h"));
        // agy's own `name` ("Five Hour Limit Remaining") is not a label; humanize() supplies one.
        assert_eq!(snap.buckets[4].label, "Gemini 4 Argon weekly");
        assert_eq!(snap.buckets[0].label, "Gemini 5-hour");
    }

    #[test]
    fn rejects_payload_without_buckets() {
        let v: Value = serde_json::from_str(r#"{"command":{"data":{"groups":[]}}}"#).unwrap();
        assert!(parse_snapshot(&v).is_err());
    }

    #[test]
    #[ignore]
    fn live_agy_cli() {
        cli::print_buckets(&fetch().expect("agy CLI query"));
    }
}
