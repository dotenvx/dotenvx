// TOML policy conformance cases.
use dotenvx_primitives::{check, policy, profile, ProfileOptions};
use std::collections::HashMap;

#[test]
fn default_optional_with_encryption_redaction_and_strict_false() {
    // default optional with encryption and redaction disabled
    let result = policy(r###"env."TOKEN" = {}"###, Some(r###".env"###));
    let rules = result.unwrap();
    let values = HashMap::from([]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
    assert!(serde_json::to_value(&rules.keys[r###"TOKEN"###])
        .unwrap()
        .get("fs")
        .is_none());
    assert!(!rules.keys[r###"TOKEN"###].stdout.redacted);
}

#[test]
fn strict_diagnostic() {
    // strict diagnostic
    let result = policy(
        r###"strict = true
env."PORT" = { type = "port" }"###,
        Some(r###".env"###),
    );
    let rules = result.unwrap();
    let values = HashMap::from([(r###"PORT"###.into(), r###"70000"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![(r###"PORT"###, r###"INVALID_ENV"###, true)];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn profile_precedence_and_normalization() {
    let source = "profiles.\"development\" = ['.env.local', '.env', './.env']\nprofiles.\"production\" = ['.env.production']\nprofiles.\"empty\" = []";
    let mut options = ProfileOptions::default();
    assert_eq!(profile(source, &options).unwrap(), ".env.local,.env");
    options
        .process_env
        .insert("NODE_ENV".into(), "production".into());
    assert_eq!(profile(source, &options).unwrap(), ".env.production");
    options
        .process_env
        .insert("DOTENV_F".into(), "./.env,.env".into());
    assert_eq!(profile(source, &options).unwrap(), "./.env");
    options.profile = Some("empty".into());
    assert_eq!(profile(source, &options).unwrap(), "");
    options.f = Some(".env.explicit".into());
    assert_eq!(profile(source, &options).unwrap(), ".env.explicit");
    options.f = Some("".into());
    assert_eq!(profile(source, &options).unwrap(), "");
}

#[test]
fn file_overlay_order_and_combined_validation() {
    let source = "env.\"X\" = { min = 1 }\nfiles.\".env.a\".strict = true\nfiles.\".env.a\".env.\"X\" = { min = 5 }\nfiles.\".env.b\".strict = false\nfiles.\".env.b\".env.\"X\" = { max = 3 }";
    assert!(policy(source, Some(".env.a,.env.b")).is_err());
    let rules = policy(source, Some(".env.a")).unwrap();
    assert!(rules.keys["X"].env.strict);
    assert_eq!(rules.keys["X"].env.min.as_deref(), Some("5"));
}

#[test]
fn syntax_error_location() {
    let error = policy("env.\"X\" = {}\r\nenv.\"Y\" = { wat = true }", None).unwrap_err();
    assert_eq!(error.location.unwrap().start.line, 2);
}

#[test]
fn exec_root_and_per_key() {
    let rules = policy(
        "exec = true\n[env]\nSAFE = { exec = false }\nOTHER = {}",
        None,
    )
    .unwrap();
    assert!(rules.keys["*"].exec);
    assert!(!rules.keys["SAFE"].exec);
    assert!(rules.keys["OTHER"].exec);

    let rules = policy("[env]\nGIT_SHA = { exec = true }", None).unwrap();
    assert!(!rules.keys["*"].exec);
    assert!(rules.keys["GIT_SHA"].exec);
}

#[test]
fn expand_root_and_per_key() {
    let rules = policy(
        "expand = false\n[env]\nURL = { expand = true }\nOTHER = {}",
        None,
    )
    .unwrap();
    assert!(!rules.keys["*"].expand);
    assert!(rules.keys["URL"].expand);
    assert!(!rules.keys["OTHER"].expand);
    assert!(policy("[env]\nA = {}", None).unwrap().keys["A"].expand);
}

#[test]
fn root_telemetry_setting() {
    let source = "telemetry = false\n[env.TOKEN]";
    assert!(policy(source, None).is_ok());
    assert_eq!(
        dotenvx_primitives::dotenvtoml_telemetry(source).unwrap(),
        Some(false)
    );
    assert_eq!(dotenvx_primitives::dotenvtoml_telemetry("").unwrap(), None);
}
