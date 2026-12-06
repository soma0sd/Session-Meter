//! claude.ai private web API client.
//!
//! Data comes from claude.ai (the same numbers its usage page shows), authenticated
//! with the browser session cookie. There is no official/public API for subscription
//! session limits, so this mirrors what the web app itself calls:
//!   GET /api/organizations            -> take orgs[0].uuid
//!   GET /api/organizations/{uuid}/usage
//! The usage response returns per-window `utilization` (percent used) + `resets_at`.
//! We parse every `{utilization, resets_at}` bucket dynamically so extra limits
//! (e.g. a model-group weekly cap) show up automatically.

use serde::Serialize;
use serde_json::Value;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::error::AppError;

const BASE: &str = "https://claude.ai/api";
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Safari/537.36";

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

#[derive(Serialize, Clone, Debug)]
pub struct UsageSnapshot {
    /// Which service this snapshot describes ("claude" | "gemini").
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
    /// Friendly subscription/plan label (e.g. "Claude Ultra"), derived from the org's
    /// rate-limit tier. Empty when unknown.
    pub subscription: String,
    pub fetched_at: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub antigravity_source: Option<AntigravitySource>,
}

#[derive(Serialize, Clone, Copy, Debug)]
#[serde(rename_all = "snake_case")]
pub enum AntigravitySource {
    Ide,
    Cli,
}

pub fn now_iso() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_default()
}

pub fn build_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(UA)
        .gzip(true)
        // Bound every request so a stalled, hung, or hostile peer cannot freeze the
        // poll loop indefinitely (reqwest has no default timeout).
        .timeout(std::time::Duration::from_secs(30))
        .connect_timeout(std::time::Duration::from_secs(10))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

fn ensure_success(url: &url::Url, code: u16, headers: &reqwest::header::HeaderMap) -> Result<(), AppError> {
    if crate::auth::is_browser_challenge(code, headers) {
        return Err(AppError::Http("Claude browser verification required".to_string()));
    }
    if url.origin().ascii_serialization() == "https://claude.ai" {
        if code == 401 {
            return Err(AppError::Unauthorized);
        }
        if (200..300).contains(&code) && matches!(url.path(), "/login" | "/login/") {
            return Err(AppError::Unauthorized);
        }
    }
    if (200..300).contains(&code) {
        Ok(())
    } else {
        Err(AppError::Http(format!("HTTP {code}")))
    }
}

async fn get_json(
    client: &reqwest::Client,
    cookie: &mut String,
    path: &str,
) -> Result<Value, AppError> {
    let resp = client
        .get(format!("{BASE}{path}"))
        .header(reqwest::header::COOKIE, cookie.as_str())
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .await?;
    ensure_success(resp.url(), resp.status().as_u16(), resp.headers())?;
    if resp.url().origin().ascii_serialization() != "https://claude.ai" {
        return Err(AppError::Http("unexpected Claude API redirect".to_string()));
    }
    let headers = resp.headers().clone();
    let raw = resp.json::<Value>()
        .await
        .map_err(|e| AppError::Parse(e.to_string()))?;
    crate::auth::merge_response_cookies(cookie, &headers, "claude.ai");
    Ok(raw)
}

fn humanize(key: &str) -> String {
    match key {
        "five_hour" => "Current session".to_string(),
        "seven_day" => "Weekly session".to_string(),
        other => {
            let mut s = other.replace('_', " ");
            if let Some(c) = s.get_mut(0..1) {
                c.make_ascii_uppercase();
            }
            s
        }
    }
}

fn bucket_order(key: &str) -> u8 {
    match key {
        "five_hour" => 0,
        "seven_day" => 1,
        _ => 2,
    }
}

fn bucket_from(key: &str, val: &Value) -> Option<Bucket> {
    let obj = val.as_object()?;
    let util = obj.get("utilization")?.as_f64()?;
    let resets_at = obj
        .get("resets_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let utilization = util.round().clamp(0.0, 100.0) as u8;
    let remaining = 100u8.saturating_sub(utilization);
    Some(Bucket {
        key: key.to_string(),
        label: humanize(key),
        remaining,
        utilization,
        resets_at,
    })
}

fn to_window(b: &Bucket) -> WindowUsage {
    WindowUsage {
        remaining: b.remaining,
        utilization: b.utilization,
        resets_at: b.resets_at.clone(),
    }
}

pub fn parse_usage(raw: &Value, org_fallback: &str) -> UsageSnapshot {
    let mut buckets: Vec<Bucket> = Vec::new();
    if let Some(obj) = raw.as_object() {
        for (key, val) in obj {
            if let Some(b) = bucket_from(key, val) {
                buckets.push(b);
            }
        }
    }
    buckets.sort_by_key(|b| bucket_order(&b.key));

    let session = buckets.iter().find(|b| b.key == "five_hour");
    let weekly = buckets.iter().find(|b| b.key == "seven_day").or_else(|| {
        buckets
            .iter()
            .find(|b| b.key.contains("seven") || b.key.contains("week"))
    });

    // Ultra accounts no longer have a 5-hour limit, so the usage response can omit `five_hour`.
    // The weekly quota is then the only headline window, carried in the first-headline slot
    // like Codex's weekly-only plans.
    let (five_hour, weekly_primary, primary_key, secondary_key) = match (session, weekly) {
        (None, Some(weekly)) => (
            Some(to_window(weekly)),
            None,
            weekly.key.clone(),
            None,
        ),
        _ => (
            session.map(to_window),
            weekly.map(to_window),
            "five_hour".to_string(),
            Some("seven_day".to_string()),
        ),
    };

    let organization_name = raw
        .get("organization_name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| org_fallback.to_string());

    UsageSnapshot {
        service_id: crate::service::CLAUDE.to_string(),
        five_hour,
        weekly_primary,
        primary_key: Some(primary_key),
        secondary_key,
        buckets,
        organization_name,
        account_email: String::new(),
        subscription: String::new(),
        fetched_at: now_iso(),
        status: "ok".to_string(),
        antigravity_source: None,
    }
}

/// Derive a friendly subscription label from the organization object. claude.ai exposes
/// `rate_limit_tier` like "default_claude_max_20x" / "default_claude_pro"; fall back to the
/// `capabilities` array ("claude_max" / "claude_pro") when the tier is absent.
fn subscription_label(org: &Value) -> String {
    let tier = org
        .get("rate_limit_tier")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let t = tier.strip_prefix("default_").unwrap_or(tier);
    // Anthropic renamed Max 5x to Max and Max 20x to Ultra (announced 2026-10-30) at the same
    // prices. The tier ids can keep the old multiplier suffix, so map them to the new names.
    let t = match t.to_ascii_lowercase().as_str() {
        "claude_max_5x" => "claude_max",
        "claude_max_20x" => "claude_ultra",
        _ => t,
    };
    // A bare "default" (or empty) tier carries no plan info -> fall through to capabilities.
    if !t.is_empty() && !t.eq_ignore_ascii_case("default") {
        let mut out = String::new();
        for part in t.split('_') {
            if !out.is_empty() {
                out.push(' ');
            }
            if part.eq_ignore_ascii_case("claude") {
                out.push_str("Claude");
            } else if part.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                out.push_str(part); // "20x", "5x"
            } else {
                let mut ch = part.chars();
                if let Some(f) = ch.next() {
                    out.extend(f.to_uppercase());
                    out.push_str(ch.as_str());
                }
            }
        }
        return out;
    }
    let caps = org.get("capabilities").and_then(|v| v.as_array());
    let has = |name: &str| {
        caps.map(|a| a.iter().any(|c| c.as_str() == Some(name)))
            .unwrap_or(false)
    };
    if has("claude_max") {
        "Claude Max".to_string()
    } else if has("claude_pro") {
        "Claude Pro".to_string()
    } else if has("claude_team") {
        "Claude Team".to_string()
    } else {
        String::new()
    }
}

fn strip_org_suffix(name: &str) -> String {
    name.strip_suffix("'s Organization")
        .unwrap_or(name)
        .trim()
        .to_string()
}

/// Extract a human display name from an account-like JSON value, checking both the root
/// and a nested `account` object, then falling back to the email local-part.
fn extract_display_name(v: &Value) -> Option<String> {
    let null = Value::Null;
    let objs = [v, v.get("account").unwrap_or(&null)];
    for obj in objs {
        for key in ["full_name", "display_name", "name"] {
            if let Some(s) = obj.get(key).and_then(|x| x.as_str()) {
                let s = s.trim();
                if !s.is_empty() {
                    return Some(s.to_string());
                }
            }
        }
    }
    for obj in objs {
        if let Some(email) = obj
            .get("email_address")
            .or_else(|| obj.get("email"))
            .and_then(|x| x.as_str())
        {
            if let Some(local) = email.split('@').next() {
                if !local.is_empty() {
                    return Some(local.to_string());
                }
            }
        }
    }
    None
}

/// Extract the full account email from an account-like JSON value (root or nested `account`).
fn extract_email(v: &Value) -> Option<String> {
    let null = Value::Null;
    for obj in [v, v.get("account").unwrap_or(&null)] {
        if let Some(email) = obj
            .get("email_address")
            .or_else(|| obj.get("email"))
            .and_then(|x| x.as_str())
        {
            let email = email.trim();
            if !email.is_empty() {
                return Some(email.to_string());
            }
        }
    }
    None
}

/// Touch the authenticated endpoint used by the usage poll and merge its response cookies.
pub async fn refresh_session(client: &reqwest::Client, cookie: &mut String) -> Result<(), AppError> {
    get_json(client, cookie, "/organizations").await.map(|_| ())
}

/// Full fetch: resolve the first organization, then its usage, then a display name.
pub async fn fetch_usage(
    client: &reqwest::Client,
    cookie: &mut String,
) -> Result<UsageSnapshot, AppError> {
    let orgs = get_json(client, cookie, "/organizations").await?;
    let org = orgs
        .as_array()
        .and_then(|a| a.first())
        .ok_or_else(|| AppError::Other("no organizations".to_string()))?;
    let uuid = org
        .get("uuid")
        .and_then(|u| u.as_str())
        .ok_or_else(|| AppError::Parse("organization uuid missing".to_string()))?
        .to_string();
    let org_name = org
        .get("name")
        .and_then(|n| n.as_str())
        .unwrap_or("")
        .to_string();
    let raw = get_json(client, cookie, &format!("/organizations/{uuid}/usage")).await?;
    let mut snapshot = parse_usage(&raw, &org_name);
    snapshot.subscription = subscription_label(org);

    // Prefer the account's real display name + email from /account; else fall back to the
    // org name without the "'s Organization" suffix. One fetch supplies both fields.
    match get_json(client, cookie, "/account").await {
        Ok(acc) => {
            snapshot.organization_name = extract_display_name(&acc)
                .unwrap_or_else(|| strip_org_suffix(&snapshot.organization_name));
            snapshot.account_email = extract_email(&acc).unwrap_or_default();
        }
        Err(_) => snapshot.organization_name = strip_org_suffix(&snapshot.organization_name),
    }
    Ok(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_claude_auth_rejections_are_unauthorized() {
        let api = "https://claude.ai/api/organizations".parse().unwrap();
        let login = "https://claude.ai/login?returnTo=%2Fsettings".parse().unwrap();
        let other = "https://example.com/login".parse().unwrap();
        let mut headers = reqwest::header::HeaderMap::new();
        assert!(matches!(ensure_success(&api, 401, &headers), Err(AppError::Unauthorized)));
        assert!(matches!(ensure_success(&login, 200, &headers), Err(AppError::Unauthorized)));
        assert!(ensure_success(&other, 200, &headers).is_ok());
        for status in [403, 429, 500, 503] {
            assert!(matches!(ensure_success(&api, status, &headers), Err(AppError::Http(_))));
        }
        headers.insert("cf-mitigated", "challenge".parse().unwrap());
        assert!(matches!(ensure_success(&api, 401, &headers), Err(AppError::Http(_))));
        assert!(matches!(ensure_success(&login, 200, &headers), Err(AppError::Http(_))));
    }

    fn window(utilization: f64) -> Value {
        json!({ "utilization": utilization, "resets_at": "2026-11-02T00:00:00Z" })
    }

    #[test]
    fn session_and_weekly_windows_keep_the_two_window_headline() {
        let snap = parse_usage(
            &json!({ "five_hour": window(40.0), "seven_day": window(10.0) }),
            "org",
        );
        assert_eq!(snap.five_hour.as_ref().map(|w| w.remaining), Some(60));
        assert_eq!(snap.weekly_primary.as_ref().map(|w| w.remaining), Some(90));
        assert_eq!(snap.primary_key.as_deref(), Some("five_hour"));
        assert_eq!(snap.secondary_key.as_deref(), Some("seven_day"));
    }

    #[test]
    fn missing_session_window_promotes_the_weekly_quota_to_the_headline() {
        let snap = parse_usage(&json!({ "seven_day": window(25.0) }), "org");
        assert_eq!(snap.five_hour.as_ref().map(|w| w.remaining), Some(75));
        assert!(snap.weekly_primary.is_none());
        assert_eq!(snap.primary_key.as_deref(), Some("seven_day"));
        assert!(snap.secondary_key.is_none());
    }

    #[test]
    fn null_session_window_is_treated_as_missing() {
        let snap = parse_usage(
            &json!({ "five_hour": null, "seven_day": window(25.0), "seven_day_opus": window(5.0) }),
            "org",
        );
        assert_eq!(snap.primary_key.as_deref(), Some("seven_day"));
        assert!(snap.secondary_key.is_none());
        assert_eq!(snap.buckets.len(), 2);
    }

    #[test]
    fn empty_usage_keeps_the_default_headline_keys() {
        let snap = parse_usage(&json!({}), "org");
        assert!(snap.five_hour.is_none());
        assert_eq!(snap.primary_key.as_deref(), Some("five_hour"));
        assert_eq!(snap.secondary_key.as_deref(), Some("seven_day"));
    }

    fn label(tier: &str) -> String {
        subscription_label(&json!({ "rate_limit_tier": tier }))
    }

    #[test]
    fn renamed_max_tiers_map_to_the_new_plan_names() {
        assert_eq!(label("default_claude_max_20x"), "Claude Ultra");
        assert_eq!(label("default_claude_max_5x"), "Claude Max");
        assert_eq!(label("default_claude_ultra"), "Claude Ultra");
        assert_eq!(label("default_claude_max"), "Claude Max");
    }

    #[test]
    fn other_tiers_and_capability_fallbacks_are_unchanged() {
        assert_eq!(label("default_claude_pro"), "Claude Pro");
        assert_eq!(
            subscription_label(&json!({ "rate_limit_tier": "default", "capabilities": ["claude_max"] })),
            "Claude Max"
        );
        assert_eq!(subscription_label(&json!({})), "");
    }
}
