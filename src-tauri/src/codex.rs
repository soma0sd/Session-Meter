//! Codex subscription limits from the local app-server.

use serde_json::{json, Value};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::api::{quota_snapshot, Bucket, UsageSnapshot};
use crate::cli::{self, QUERY_TIMEOUT};
use crate::error::AppError;
use crate::service::CODEX;

pub fn fetch(authenticated: &mut Option<bool>) -> Result<UsageSnapshot, AppError> {
    cli::run(CODEX, &["login", "status"], QUERY_TIMEOUT)?.require_success(CODEX)?;
    *authenticated = Some(true);

    let mut rpc = cli::Rpc::start(CODEX, &["app-server"], QUERY_TIMEOUT)?;
    rpc.send(json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "clientInfo": { "name": "sessionmeter", "title": "SessionMeter", "version": env!("CARGO_PKG_VERSION") }
        }
    }))?;
    rpc.response(1)?;
    rpc.send(json!({"jsonrpc": "2.0", "method": "initialized"}))?;
    rpc.send(json!({"jsonrpc": "2.0", "id": 2, "method": "account/rateLimits/read"}))?;
    parse_usage(&rpc.response(2)?)
}

fn parse_usage(raw: &Value) -> Result<UsageSnapshot, AppError> {
    let limits = raw
        .pointer("/rateLimitsByLimitId/codex")
        .filter(|value| value.is_object())
        .unwrap_or(&raw["rateLimits"]);
    let mut buckets = Vec::new();
    for (minutes, key, label) in [
        (300, "codex-5h", "Codex 5-hour"),
        (10080, "codex-weekly", "Codex weekly"),
    ] {
        let bucket = [&limits["primary"], &limits["secondary"]]
            .into_iter()
            .filter(|window| {
                window["windowDurationMins"]
                    .as_u64()
                    .is_some_and(|actual| actual.abs_diff(minutes) <= 1)
            })
            .find_map(|window| bucket_from(window, key, label));
        buckets.extend(bucket);
    }
    if buckets.is_empty() {
        return Err(AppError::Parse("Codex usage windows missing".into()));
    }
    let mut snapshot = quota_snapshot(CODEX, buckets);
    snapshot.organization_name = "Codex".into();
    snapshot.subscription = plan_label(limits["planType"].as_str().unwrap_or_default()).into();
    Ok(snapshot)
}

fn bucket_from(raw: &Value, key: &str, label: &str) -> Option<Bucket> {
    let used = raw["usedPercent"]
        .as_f64()
        .filter(|used| (0.0..=100.0).contains(used))?;
    let reset = &raw["resetsAt"];
    let resets_at = if reset.is_null() {
        String::new()
    } else {
        OffsetDateTime::from_unix_timestamp(reset.as_i64()?)
            .ok()?
            .format(&Rfc3339)
            .ok()?
    };
    let utilization = used.round() as u8;
    Some(Bucket {
        key: key.into(),
        label: label.into(),
        remaining: 100 - utilization,
        utilization,
        resets_at,
    })
}

fn plan_label(plan: &str) -> &str {
    match plan {
        "free" => "ChatGPT Free",
        "go" => "ChatGPT Go",
        "plus" => "ChatGPT Plus",
        "pro" | "prolite" | "promax" => "ChatGPT Pro",
        "team" => "ChatGPT Team",
        "business" | "self_serve_business_prolite" | "self_serve_business_usage_based" => {
            "ChatGPT Business"
        }
        "enterprise" | "ent26" | "enterprise_cbp_automation" | "enterprise_cbp_usage_based" => {
            "ChatGPT Enterprise"
        }
        "edu" => "ChatGPT Edu",
        "edu_plus" => "ChatGPT Edu Plus",
        "edu_pro" => "ChatGPT Edu Pro",
        "sci" => "ChatGPT Sci",
        "sci_plus" => "ChatGPT Sci Plus",
        "unknown" => "",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(minutes: u64, used: f64) -> Value {
        json!({"usedPercent": used, "windowDurationMins": minutes, "resetsAt": 1796896246})
    }

    #[test]
    fn orders_windows_by_duration() {
        let snapshot = parse_usage(&json!({"rateLimits": {
            "primary": window(10080, 71.0), "secondary": window(300, 34.6), "planType": "plus"
        }}))
        .unwrap();
        assert_eq!(snapshot.primary_key.as_deref(), Some("codex-5h"));
        assert_eq!(snapshot.secondary_key.as_deref(), Some("codex-weekly"));
        assert_eq!(snapshot.five_hour.unwrap().remaining, 65);
        assert_eq!(snapshot.weekly_primary.unwrap().remaining, 29);
        assert_eq!(
            snapshot.buckets[1].resets_at,
            OffsetDateTime::from_unix_timestamp(1796896246)
                .unwrap()
                .format(&Rfc3339)
                .unwrap()
        );
        assert_eq!(snapshot.subscription, "ChatGPT Plus");
    }

    #[test]
    fn promotes_weekly_window_when_session_is_absent() {
        let snapshot = parse_usage(&json!({"rateLimitsByLimitId": {"codex": {
            "primary": window(10079, 71.0), "secondary": null, "planType": "prolite"
        }}}))
        .unwrap();
        assert_eq!(snapshot.primary_key.as_deref(), Some("codex-weekly"));
        assert_eq!(snapshot.five_hour.unwrap().remaining, 29);
        assert!(snapshot.secondary_key.is_none());
        assert!(snapshot.weekly_primary.is_none());
        assert_eq!(snapshot.subscription, "ChatGPT Pro");
    }

    #[test]
    fn rejects_usage_without_supported_windows() {
        assert!(matches!(
            parse_usage(&json!({"rateLimits": {"primary": null, "secondary": window(60, 71.0)}})),
            Err(AppError::Parse(_))
        ));
    }

    #[test]
    fn ignores_notifications_and_unrelated_responses() {
        let stream = r#"
{"method":"configWarning","params":{}}
{"id":1,"result":{}}
{"method":"remoteControl/status/changed"}
{"id":2,"result":{"marker":true}}
"#;
        let result = stream
            .lines()
            .find_map(|line| cli::rpc_response(line, 2))
            .unwrap()
            .unwrap();
        assert_eq!(result["marker"], true);
        assert!(matches!(
            cli::rpc_response(r#"{"id":2,"error":{"message":"Not logged in"}}"#, 2),
            Some(Err(AppError::Unauthorized))
        ));
    }

    #[test]
    #[ignore]
    fn live_codex_cli() {
        cli::print_buckets(&fetch(&mut None).expect("Codex CLI query"));
    }
}
