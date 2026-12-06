use dotenvx_primitives::injectsummary;

#[test]
fn formats_count_and_optional_filenames() {
    assert_eq!(injectsummary(0, &[]), "⟐ injected env (0)");
    assert_eq!(injectsummary(1, &[]), "⟐ injected env (1)");
    assert_eq!(
        injectsummary(2, &[".env", ".env.local"]),
        "⟐ injected env (2) from .env, .env.local"
    );
    assert_eq!(injectsummary(3, &[".env"]), "⟐ injected env (3) from .env");
}

#[test]
fn preserves_source_order_duplicates_and_unicode() {
    let files = [
        "配置/.env.local",
        "directory with spaces/.env",
        "配置/.env.local",
    ];
    assert_eq!(
        injectsummary(12, &files),
        "⟐ injected env (12) from 配置/.env.local, directory with spaces/.env, 配置/.env.local"
    );
}

#[test]
fn empty_source_names_follow_javascript_join_behavior() {
    assert_eq!(injectsummary(1, &[""]), "⟐ injected env (1)");
    assert_eq!(
        injectsummary(1, &["", ".env"]),
        "⟐ injected env (1) from , .env"
    );
}

use dotenvx_primitives::{injectsummary_sources, injectsummary_with_metadata, InjectSummaryFile};

fn row(filepath: &str, key: &str, source: &str) -> InjectSummaryFile {
    InjectSummaryFile {
        filepath: filepath.into(),
        public_keys: vec![key.into()],
        key_custodies: vec![source.into()],
    }
}

#[test]
fn metadata_keeps_custody_beside_each_file() {
    let rows = vec![
        row(".env", "031f20abc", "armored"),
        row(".env.production", "028a91def", "armor"),
        row(".env.local", "021234abc", "environment"),
    ];
    assert_eq!(injectsummary_with_metadata(3, &rows),
        "⟐ injected env (3) from .env (031 F20) via Armor ⛨; .env.production (028 A91) via Armor ⛨; .env.local (021 234) via Env ⛉");
    let sources = injectsummary_sources(&rows);
    assert_eq!(
        sources.files,
        [
            ".env (031 F20) via Armor ⛨",
            ".env.production (028 A91) via Armor ⛨",
            ".env.local (021 234) via Env ⛉"
        ]
    );
    assert_eq!(sources.suffix, "");
}

#[test]
fn formats_all_custody_labels() {
    let keyring_label = match std::env::consts::OS {
        "macos" => "macOS Keychain ⛉",
        "windows" => "Windows Credential Manager ⛉",
        "linux" => "Linux Secret Service ⛉",
        _ => "Keyring ⛉",
    };
    for (source, expected) in [
        ("keyring", keyring_label),
        ("native", keyring_label),
        ("macosKeychain", "macOS Keychain ⛉"),
        ("windowsCredentialManager", "Windows Credential Manager ⛉"),
        ("linuxSecretService", "Linux Secret Service ⛉"),
        ("env-keys", ".env.keys ⛉"),
        ("file", ".env.keys ⛉"),
        (".env.keys", ".env.keys ⛉"),
        ("onepassword", "1Password ⛊"),
        ("bitwarden", "Bitwarden ⛊"),
        ("enclaved", "Armor Enclave ◊"),
        ("custom", "custom"),
        ("", "source unknown"),
    ] {
        assert_eq!(
            injectsummary_sources(&[row(".env", "031f20", source)]).files[0],
            format!(".env (031 F20) via {expected}")
        );
    }
}

#[test]
fn handles_plain_files_missing_sources_and_multiple_keys() {
    assert_eq!(injectsummary_with_metadata(0, &[]), "⟐ injected env (0)");
    let plain = InjectSummaryFile {
        filepath: ".env".into(),
        ..Default::default()
    };
    assert_eq!(
        injectsummary_with_metadata(1, &[plain]),
        "⟐ injected env (1) from .env"
    );
    let missing = InjectSummaryFile {
        filepath: ".env".into(),
        public_keys: vec!["031f20".into(), "028a91".into()],
        ..Default::default()
    };
    assert_eq!(
        injectsummary_with_metadata(2, &[missing]),
        "⟐ injected env (2) from .env (031 F20, 028 A91)"
    );
}

#[test]
fn groups_mixed_custody_and_plain_files() {
    let rows = vec![
        row(".env", "0340dd", ".env.keys"),
        row(".env.production", "0296a0", "macosKeychain"),
        InjectSummaryFile {
            filepath: ".env.local".into(),
            ..Default::default()
        },
    ];
    assert_eq!(injectsummary_with_metadata(3, &rows), "⟐ injected env (3) from .env (034 0DD) via .env.keys ⛉; .env.production (029 6A0) via macOS Keychain ⛉; .env.local");
}

#[test]
fn deduplicates_custody_aliases_within_each_file() {
    let row = InjectSummaryFile {
        filepath: ".env".into(),
        public_keys: vec!["031f20".into(), "028a91".into(), "021234".into()],
        key_custodies: vec!["armor".into(), "armored".into(), "environment".into()],
    };
    assert_eq!(
        injectsummary_with_metadata(3, &[row]),
        "⟐ injected env (3) from .env (031 F20, 028 A91, 021 234) via Armor ⛨, Env ⛉"
    );
}

#[test]
fn custody_values_are_independent_of_public_keys() {
    let row = InjectSummaryFile {
        filepath: ".env".into(),
        key_custodies: vec!["environment".into(), "custom".into()],
        ..Default::default()
    };
    assert_eq!(
        injectsummary_sources(&[row]).files,
        [".env via Env ⛉, custom"]
    );
}
