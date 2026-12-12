//! Claude Code subscription usage and account status.

use std::sync::LazyLock;
use std::time::Duration;

use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveTime, SecondsFormat, TimeZone, Utc};
use regex::Regex;
use serde_json::Value;

use crate::api::{quota_snapshot, Bucket, UsageSnapshot};
use crate::cli::{self, QUERY_TIMEOUT};
use crate::error::AppError;
use crate::service::CLAUDE;

/// `/usage` also summarizes the local session transcripts, so it usually takes several seconds
/// and can pass `QUERY_TIMEOUT` on a machine with a large history under load.
const USAGE_TIMEOUT: Duration = Duration::from_secs(60);

pub fn fetch(authenticated: &mut Option<bool>) -> Result<UsageSnapshot, AppError> {
    let status = cli::run(CLAUDE, &["auth", "status", "--json"], QUERY_TIMEOUT)?;
    let account = cli::decode(&status.stdout, CLAUDE);
    if account
        .as_ref()
        .ok()
        .and_then(|value| value["loggedIn"].as_bool())
        == Some(false)
    {
        return Err(AppError::Unauthorized);
    }
    status.require_success(CLAUDE)?;
    let account = account?;
    if account["loggedIn"].as_bool() != Some(true) {
        return Err(AppError::Parse("Claude login status missing".into()));
    }
    *authenticated = Some(true);

    let usage = cli::run(
        CLAUDE,
        // No session file: Codex Desktop imports saved Claude sessions as chats.
        &[
            "-p",
            "/usage",
            "--no-session-persistence",
            // Without this every poll also starts the user's MCP servers.
            "--strict-mcp-config",
            "--output-format",
            "json",
        ],
        USAGE_TIMEOUT,
    )?;
    usage.require_success(CLAUDE)?;
    let payload = cli::decode(&usage.stdout, CLAUDE)?;
    let result = payload["result"]
        .as_str()
        .ok_or_else(|| AppError::Parse("Claude usage result missing".into()))?;
    let zone = iana_time_zone::get_timezone().ok();
    let mut snapshot = parse_usage(result, &Local::now(), zone.as_deref())?;
    snapshot.account_email = account["email"].as_str().unwrap_or_default().into();
    let org = account["orgName"].as_str().unwrap_or_default();
    snapshot.organization_name = account["displayName"]
        .as_str()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| org.strip_suffix("'s Organization").unwrap_or(org))
        .trim()
        .into();
    if snapshot.organization_name.is_empty() {
        snapshot.organization_name = snapshot
            .account_email
            .split('@')
            .next()
            .unwrap_or_default()
            .into();
    }
    snapshot.subscription = subscription_label(&account);
    Ok(snapshot)
}

fn subscription_label(account: &Value) -> String {
    let tier = account["planTier"].as_str().unwrap_or_default();
    let tier = tier.strip_prefix("claude_").unwrap_or(tier);
    let kind = account["subscriptionType"].as_str().unwrap_or_default();
    match (tier, kind) {
        ("max_20x" | "ultra", _) => "Claude Ultra".into(),
        ("max_5x" | "max", _) => "Claude Max".into(),
        ("pro", _) => "Claude Pro".into(),
        (_, "max") => "Claude Max".into(),
        (_, "pro") => "Claude Pro".into(),
        (_, "team") => "Claude Team".into(),
        (_, "enterprise") => "Claude Enterprise".into(),
        (_, "free") => "Claude Free".into(),
        _ => String::new(),
    }
}

fn parse_usage<Tz: TimeZone>(
    text: &str,
    now: &DateTime<Tz>,
    zone: Option<&str>,
) -> Result<UsageSnapshot, AppError> {
    static LINE: LazyLock<Regex> = LazyLock::new(|| {
        // The CLI puts extra segments before the reset time, such as "day 5 of 7".
        Regex::new(r"^(Current [^:]+):\s*(\d+)% used\b(?:.*·\s*resets\s+(.+))?$").unwrap()
    });
    let mut buckets: Vec<Bucket> = Vec::new();
    for line in text.lines() {
        let Some(fields) = LINE.captures(line.trim()) else {
            continue;
        };
        let Some(key) = bucket_key(&fields[1]) else {
            continue;
        };
        let Some(utilization) = fields[2].parse::<u8>().ok().filter(|n| *n <= 100) else {
            continue;
        };
        if buckets.iter().any(|bucket| bucket.key == key) {
            continue;
        }
        let label = match key.as_str() {
            "five_hour" => "Current session".into(),
            "seven_day" => "Weekly session".into(),
            _ => format!("Seven day {}", key["seven_day_".len()..].replace('_', " ")),
        };
        buckets.push(Bucket {
            key,
            label,
            remaining: 100 - utilization,
            utilization,
            resets_at: fields
                .get(3)
                .and_then(|reset| parse_reset(reset.as_str(), now, zone))
                .unwrap_or_default(),
        });
    }
    // A per-model window alone must not stand in for the account limit.
    if !buckets
        .iter()
        .any(|bucket| bucket.key == "five_hour" || bucket.key == "seven_day")
    {
        return Err(AppError::Parse("Claude usage windows missing".into()));
    }
    buckets.sort_by(|a, b| a.key.cmp(&b.key));
    let mut snapshot = quota_snapshot(CLAUDE, buckets);
    if snapshot.secondary_key.as_deref() != Some("seven_day") {
        snapshot.weekly_primary = None;
        snapshot.secondary_key = None;
    }
    Ok(snapshot)
}

fn bucket_key(title: &str) -> Option<String> {
    match title {
        "Current session" => Some("five_hour".into()),
        "Current week" | "Current week (all models)" => Some("seven_day".into()),
        _ => {
            let model = title.strip_prefix("Current week (")?.strip_suffix(')')?;
            let model = model
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("_")
                .to_ascii_lowercase();
            (!model.is_empty()).then(|| format!("seven_day_{model}"))
        }
    }
}

fn parse_reset<Tz: TimeZone>(text: &str, now: &DateTime<Tz>, zone: Option<&str>) -> Option<String> {
    let (clock, reset_zone) = text.strip_suffix(')')?.rsplit_once(" (")?;
    if !zone?.eq_ignore_ascii_case(reset_zone) {
        return None;
    }
    let (date, clock) = match clock.split_once(',') {
        Some((date, clock)) => (Some(date.trim()), clock.trim()),
        None => (None, clock.trim()),
    };
    let clock = clock.to_ascii_uppercase();
    let time = if clock.contains(':') {
        NaiveTime::parse_from_str(&clock, "%I:%M%p").ok()?
    } else {
        let (hour, period) = clock.split_at_checked(clock.len().checked_sub(2)?)?;
        NaiveTime::parse_from_str(&format!("{hour}:00{period}"), "%I:%M%p").ok()?
    };
    let timezone = now.timezone();
    let utc_after = |day: NaiveDate| {
        let mapping = timezone.from_local_datetime(&day.and_time(time));
        [mapping.clone().earliest(), mapping.latest()]
            .into_iter()
            .flatten()
            .find(|candidate| candidate > now)
            .map(|candidate| {
                candidate
                    .with_timezone(&Utc)
                    .to_rfc3339_opts(SecondsFormat::Secs, true)
            })
    };
    match date {
        Some(date) => (now.year()..=now.year() + 4).find_map(|year| {
            let day = NaiveDate::parse_from_str(&format!("{date} {year}"), "%b %e %Y").ok()?;
            if day < now.date_naive() {
                return None;
            }
            utc_after(day)
        }),
        None => utc_after(now.date_naive()).or_else(|| utc_after(now.date_naive().succ_opt()?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;
    use serde_json::json;

    fn now() -> DateTime<FixedOffset> {
        FixedOffset::east_opt(9 * 3600)
            .unwrap()
            .with_ymd_and_hms(2026, 12, 10, 14, 0, 0)
            .unwrap()
    }

    #[test]
    fn weekly_only_account_uses_the_all_models_headline() {
        let result = "Current week (all models): 28% used · resets Dec 14, 12:59pm (Asia/Seoul)\nCurrent week (Fable): 0% used · resets Dec 14, 1pm (Asia/Seoul)";
        let snapshot = parse_usage(result, &now(), Some("Asia/Seoul")).unwrap();
        assert_eq!(snapshot.primary_key.as_deref(), Some("seven_day"));
        assert!(snapshot.secondary_key.is_none());
        assert!(snapshot.weekly_primary.is_none());
        assert_eq!(snapshot.five_hour.unwrap().remaining, 72);
        assert_eq!(snapshot.buckets[0].resets_at, "2026-12-14T03:59:00Z");
        assert_eq!(snapshot.buckets[1].key, "seven_day_fable");
        assert_eq!(snapshot.buckets[1].resets_at, "2026-12-14T04:00:00Z");
    }

    #[test]
    fn session_uses_next_local_time_and_ignores_unknown_lines() {
        let result = "Future notice\nCurrent session: 12% used · resets 1pm (Asia/Seoul)\nCurrent week (all models): 28% used · resets Dec 1, 1pm (Asia/Seoul)\nCurrent other: 1% used · resets 4pm (Asia/Seoul)";
        let snapshot = parse_usage(result, &now(), Some("Asia/Seoul")).unwrap();
        assert_eq!(snapshot.buckets.len(), 2);
        assert_eq!(snapshot.primary_key.as_deref(), Some("five_hour"));
        assert_eq!(snapshot.secondary_key.as_deref(), Some("seven_day"));
        assert_eq!(snapshot.buckets[0].resets_at, "2026-12-11T04:00:00Z");
        assert_eq!(snapshot.buckets[1].resets_at, "2027-12-01T04:00:00Z");
    }

    #[test]
    fn extra_segments_before_the_reset_keep_the_window() {
        let result = "Current week (all models): 51% used · day 5 of 7 · resets Dec 14, 1pm (Asia/Seoul)\nCurrent week (Fable): 0% used · resets Dec 14, 1pm (Asia/Seoul)";
        let snapshot = parse_usage(result, &now(), Some("Asia/Seoul")).unwrap();
        assert_eq!(snapshot.primary_key.as_deref(), Some("seven_day"));
        assert_eq!(snapshot.five_hour.unwrap().remaining, 49);
        assert_eq!(snapshot.buckets[0].resets_at, "2026-12-14T04:00:00Z");
    }

    #[test]
    fn model_window_alone_is_a_parse_error() {
        assert!(matches!(
            parse_usage("Current week (Fable): 0% used", &now(), None),
            Err(AppError::Parse(_))
        ));
    }

    #[test]
    fn model_window_does_not_replace_a_missing_account_weekly_window() {
        let result = "Current session: 12% used · resets 1pm (Asia/Seoul)\nCurrent week (Fable): 0% used · resets Dec 14, 1pm (Asia/Seoul)";
        let snapshot = parse_usage(result, &now(), Some("Asia/Seoul")).unwrap();
        assert_eq!(snapshot.primary_key.as_deref(), Some("five_hour"));
        assert!(snapshot.secondary_key.is_none());
        assert!(snapshot.weekly_primary.is_none());
        assert_eq!(snapshot.buckets[1].key, "seven_day_fable");
    }

    #[test]
    fn timezone_mismatch_keeps_the_percentage() {
        let snapshot = parse_usage(
            "Current session: 12% used · resets 3:40pm (America/New_York)",
            &now(),
            Some("Asia/Seoul"),
        )
        .unwrap();
        assert_eq!(snapshot.buckets[0].remaining, 88);
        assert!(snapshot.buckets[0].resets_at.is_empty());
        assert_eq!(
            parse_reset("3:40pm (Asia/Seoul)", &now(), Some("Asia/Seoul")).as_deref(),
            Some("2026-12-10T06:40:00Z")
        );
    }

    #[test]
    fn cost_summary_without_usage_is_a_parse_error() {
        assert!(matches!(
            parse_usage(
                "Estimated cost: $0.0000\nUsage: 0 input, 0 output",
                &now(),
                None
            ),
            Err(AppError::Parse(_))
        ));
        assert_eq!(
            subscription_label(&json!({"subscriptionType":"max","planTier":"max_20x"})),
            "Claude Ultra"
        );
        assert_eq!(
            subscription_label(&json!({"subscriptionType":"max","planTier":"max_5x"})),
            "Claude Max"
        );
    }

    #[test]
    #[ignore]
    fn live_claude_cli() {
        cli::print_buckets(&fetch(&mut None).expect("Claude CLI query"));
    }
}
