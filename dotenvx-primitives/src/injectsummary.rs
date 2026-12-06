/// Public metadata only. Never supply private keys or environment values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InjectSummaryFile {
    pub filepath: String,
    pub public_keys: Vec<String>,
    /// An empty list means no custody annotation. An empty label means unknown custody.
    pub key_custodies: Vec<String>,
}

/// Per-file annotations with custody labels. The legacy suffix is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InjectSummarySources {
    pub files: Vec<String>,
    pub suffix: String,
}

fn source_name(source: &str) -> &str {
    match source {
        "keyring" | "native" => match std::env::consts::OS {
            "macos" => "macOS Keychain ⛉",
            "windows" => "Windows Credential Manager ⛉",
            "linux" => "Linux Secret Service ⛉",
            _ => "Keyring ⛉",
        },
        "macosKeychain" => "macOS Keychain ⛉",
        "windowsCredentialManager" => "Windows Credential Manager ⛉",
        "linuxSecretService" => "Linux Secret Service ⛉",
        "env-keys" | "file" | ".env.keys" => ".env.keys ⛉",
        "environment" => "Env ⛉",
        "onepassword" => "1Password ⛊",
        "bitwarden" => "Bitwarden ⛊",
        "armor" | "armored" => "Armor ⛨",
        "enclaved" => "Armor Enclave ◊",
        "" => "source unknown",
        other => other,
    }
}

/// Format the first six payload characters of a public key for terminal output.
pub fn public_key_display(public_key: &str) -> String {
    let core = crate::public_key_metadata(public_key).0;
    if crate::public_key_algorithm(public_key) == Some("mlkem768") {
        let payload = core
            .strip_prefix("DOTENV-PUBLIC-KEY-3-MLKEM768-")
            .expect("ML-KEM public key");
        return format!("{} {}", &payload[..3], &payload[3..6]);
    }
    let code: String = crate::public_key_hex(public_key)
        .unwrap_or(public_key)
        .chars()
        .take(6)
        .collect::<String>()
        .to_uppercase();
    let first: String = code.chars().take(3).collect();
    let rest: String = code.chars().skip(3).collect();
    if rest.is_empty() {
        first
    } else {
        format!("{first} {rest}")
    }
}

/// Formats filenames and unique sources in first-seen order, matching JS
/// `injectsummary.sources()`. Does not resolve keys or access providers.
pub fn injectsummary_sources(rows: &[InjectSummaryFile]) -> InjectSummarySources {
    let files = rows
        .iter()
        .map(|row| {
            let mut sources: Vec<String> = Vec::new();
            for custody in &row.key_custodies {
                let source = source_name(custody);
                if !sources.iter().any(|seen| seen == source) {
                    sources.push(source.to_owned());
                }
            }
            let codes = if row.public_keys.is_empty() {
                String::new()
            } else {
                format!(
                    " ({})",
                    row.public_keys
                        .iter()
                        .map(|key| public_key_display(key))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            let custody = if !sources.is_empty() {
                format!(" via {}", sources.join(", "))
            } else {
                String::new()
            };
            format!("{}{codes}{custody}", row.filepath)
        })
        .collect();
    InjectSummarySources {
        files,
        suffix: String::new(),
    }
}

/// Formats injection metadata without logging, reading env values, or adding colors.
/// Existing filename-only callers retain their original API and output.
pub fn injectsummary(count: usize, files: &[&str]) -> String {
    let source = files.join(", ");
    let mut summary = format!("⟐ injected env ({count})");
    if !source.is_empty() {
        summary.push_str(" from ");
        summary.push_str(&source);
    }
    summary
}

/// Rust counterpart of JS `injectsummary(count, metadataRows)`.
pub fn injectsummary_with_metadata(count: usize, rows: &[InjectSummaryFile]) -> String {
    let summary = injectsummary_sources(rows);
    let source = summary.files.join("; ");
    if source.is_empty() {
        format!("⟐ injected env ({count})")
    } else {
        format!("⟐ injected env ({count}) from {source}")
    }
}
