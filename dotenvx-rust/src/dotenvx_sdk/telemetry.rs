//! Transports for anonymous CLI telemetry and authenticated Armor activity.
use serde_json::{json, Value};
use std::time::Duration;
use time::OffsetDateTime;

const DEFAULT_HOSTNAME: &str = "https://armor.dotenvx.com";

#[derive(Clone, Copy)]
pub enum CliEvent {
    Run,
    Get,
    Set,
    Del,
    Encrypt,
    Decrypt,
    Keypair,
    Protect,
    Install,
    Update,
    Uninstall,
}

impl CliEvent {
    pub fn name(self) -> &'static str {
        match self {
            Self::Run => "cli/run",
            Self::Get => "cli/get",
            Self::Set => "cli/set",
            Self::Del => "cli/del",
            Self::Encrypt => "cli/encrypt",
            Self::Decrypt => "cli/decrypt",
            Self::Keypair => "cli/keypair",
            Self::Protect => "cli/protect",
            Self::Install => "cli/install",
            Self::Update => "cli/update",
            Self::Uninstall => "cli/uninstall",
        }
    }
}

pub fn send(event: CliEvent, version: &str, success: bool, hostname: Option<&str>) {
    let Some(endpoint) = endpoint(hostname.unwrap_or(DEFAULT_HOSTNAME)) else {
        return;
    };
    send_payload(
        endpoint,
        payload(event, version, success, OffsetDateTime::now_utc()),
        None,
    );
}

pub fn send_armor(event: CliEvent, version: &str, success: bool, hostname: &str, token: &str) {
    let Some(endpoint) = endpoint_path(hostname, "/api/events") else {
        return;
    };
    send_payload(
        endpoint,
        payload(event, version, success, OffsetDateTime::now_utc()),
        Some(token),
    );
}

fn send_payload(endpoint: ureq::http::Uri, payload: Value, token: Option<&str>) {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_millis(500)))
        .max_redirects(0)
        .build()
        .into();
    let request = agent
        .post(endpoint)
        .header("Content-Type", "application/json");
    let request = if let Some(token) = token {
        request.header("Authorization", format!("Bearer {token}"))
    } else {
        request
    };
    let _ = request.send(payload.to_string());
}

fn endpoint(hostname: &str) -> Option<ureq::http::Uri> {
    endpoint_path(hostname, "/api/telemetry")
}

fn endpoint_path(hostname: &str, path: &str) -> Option<ureq::http::Uri> {
    let base: ureq::http::Uri = hostname.parse().ok()?;
    if base.authority()?.as_str().contains('@') || hostname.contains(['?', '#']) {
        return None;
    }
    match (base.scheme_str(), base.host()) {
        (Some("https"), Some(_)) | (Some("http"), Some("localhost" | "127.0.0.1" | "[::1]")) => {
            format!("{}{path}", hostname.trim_end_matches('/'))
                .parse()
                .ok()
        }
        _ => None,
    }
}

fn payload(event: CliEvent, version: &str, success: bool, now: OffsetDateTime) -> Value {
    let occurred_at = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    );
    json!({
      "events": [{
        "name": event.name(),
        "occurred_at": occurred_at,
        "outcome": if success { "success" } else { "unsuccessful" },
        "metadata": {
          "phase": "complete",
          "cli_version": version,
          "os": std::env::consts::OS,
          "arch": std::env::consts::ARCH,
        },
      }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_accepts_loopback_and_rejects_credentials() {
        assert_eq!(
            endpoint("http://127.0.0.1:3000/").unwrap().to_string(),
            "http://127.0.0.1:3000/api/telemetry"
        );
        assert!(endpoint("https://user:password@example.com").is_none());
        assert!(endpoint("http://example.com").is_none());
        assert_eq!(
            endpoint_path("http://localhost:3000", "/api/events")
                .unwrap()
                .to_string(),
            "http://localhost:3000/api/events"
        );
        for host in [
            "https://user:secret@example.com",
            "https://example.com?token=secret",
            "https://example.com#fragment",
            "http://example.com",
        ] {
            assert!(endpoint_path(host, "/api/events").is_none());
        }
    }

    #[test]
    fn payload_matches_radar_schema() {
        let now = OffsetDateTime::from_unix_timestamp(1_700_000_000).unwrap();
        for (event, name) in [
            (CliEvent::Run, "cli/run"),
            (CliEvent::Get, "cli/get"),
            (CliEvent::Set, "cli/set"),
            (CliEvent::Del, "cli/del"),
            (CliEvent::Encrypt, "cli/encrypt"),
            (CliEvent::Decrypt, "cli/decrypt"),
            (CliEvent::Keypair, "cli/keypair"),
            (CliEvent::Protect, "cli/protect"),
            (CliEvent::Install, "cli/install"),
            (CliEvent::Update, "cli/update"),
            (CliEvent::Uninstall, "cli/uninstall"),
        ] {
            for (success, outcome) in [(true, "success"), (false, "unsuccessful")] {
                assert_eq!(
                    payload(event, "0.3.11", success, now),
                    json!({
                      "events": [{
                        "name": name,
                        "occurred_at": "2023-11-14T22:13:20Z",
                        "outcome": outcome,
                        "metadata": {
                          "phase": "complete",
                          "cli_version": "0.3.11",
                          "os": std::env::consts::OS,
                          "arch": std::env::consts::ARCH,
                        },
                      }],
                    })
                );
            }
        }
    }
}
