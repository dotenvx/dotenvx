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
