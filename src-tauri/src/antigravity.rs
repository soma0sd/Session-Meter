//! Antigravity quota from the local agy CLI.

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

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

/// Endpoint agy contacts to renew its access token.
const TOKEN_URL: &str = "https://oauth2.googleapis.com/";
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
/// agy writes this to its log when it opens the browser sign-in page.
const OAUTH_MARKER: &str = "Print mode: triggering interactive OAuth";
const OAUTH_COOLDOWN: Duration = Duration::from_secs(30 * 60);
static OAUTH_SEEN: Mutex<Option<Instant>> = Mutex::new(None);

/// Whether the server answers over HTTP(S), whatever the status. Unlike a bare TCP connection
/// this fails behind a captive portal, and it follows the proxy environment variables as agy does.
fn reachable(url: &str) -> bool {
    reqwest::blocking::Client::builder()
        .timeout(PROBE_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .and_then(|client| client.head(url).send())
        .is_ok()
}

fn cooling_down(oauth_seen: Option<Instant>, now: Instant) -> bool {
    oauth_seen.is_some_and(|seen| now.duration_since(seen) < OAUTH_COOLDOWN)
}

fn query(log: &Path) -> Result<UsageSnapshot, AppError> {
    let log = log.to_string_lossy();
    let output = cli::run(
        "agy",
        &[
            "--log-file",
            &log,
            "-p",
            "/usage",
            "--output-format",
            "json",
        ],
        QUERY_TIMEOUT,
    )
    .map_err(|_| AppError::NotRunning)?;
    output
        .require_success("agy")
        .map_err(|_| AppError::NotRunning)?;
    parse_snapshot(&cli::decode(&output.stdout, "agy").map_err(|_| AppError::NotRunning)?)
}

pub fn fetch() -> Result<UsageSnapshot, AppError> {
    // When agy cannot renew its token it falls back to interactive OAuth, which opens a browser
    // sign-in page on every poll. Do not repeat that soon after it happened (revoked token), and
    // do not start agy at all without a connection to the token server (offline).
    if cooling_down(*OAUTH_SEEN.lock().unwrap(), Instant::now()) {
        return Err(AppError::NotRunning);
    }
    if !cli::installed("agy") {
        return Err(AppError::NotRunning);
    }
    if !reachable(TOKEN_URL) {
        return Err(AppError::Other("offline, agy query skipped".into()));
    }
    // A fixed name in the app data folder: a log left behind by a killed app is replaced next time.
    let log = cli::working_dir().join("agy-query.log");
    let _ = fs::remove_file(&log);
    let result = query(&log);
    let asked_sign_in =
        fs::read(&log).is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains(OAUTH_MARKER));
    let _ = fs::remove_file(&log);
    if asked_sign_in && result.is_err() {
        *OAUTH_SEEN.lock().unwrap() = Some(Instant::now());
    }
    result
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
    fn any_http_response_counts_as_reachable() {
        use std::io::{Read, Write};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 1024]);
            stream
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
                .unwrap();
        });
        assert!(reachable(&format!("http://127.0.0.1:{port}/")));
        server.join().unwrap();
        // The server is gone, so the connection is refused.
        assert!(!reachable(&format!("http://127.0.0.1:{port}/")));
    }

    #[test]
    fn sign_in_prompt_pauses_queries_for_the_cooldown() {
        let seen = Instant::now();
        assert!(!cooling_down(None, seen));
        assert!(cooling_down(
            Some(seen),
            seen + OAUTH_COOLDOWN - Duration::from_secs(1)
        ));
        assert!(!cooling_down(Some(seen), seen + OAUTH_COOLDOWN));
    }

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
