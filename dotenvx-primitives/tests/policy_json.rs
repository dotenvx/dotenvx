use dotenvx_primitives::policy;
use serde_json::Value;

#[test]
fn policy_json_matches_the_javascript_shared_fixtures() {
    let fixtures: Value = serde_json::from_str(include_str!("fixtures/policy-json.json")).unwrap();
    for fixture in fixtures.as_array().unwrap() {
        let rules = policy(
            fixture["source"].as_str().unwrap(),
            fixture["file"].as_str(),
        )
        .unwrap();
        let serialized = serde_json::to_string(&rules).unwrap();
        let actual: Value = serde_json::from_str(&serialized).unwrap();
        assert_eq!(actual, fixture["expected"], "{}", fixture["name"]);
        assert!(!serialized.contains("Disabled"));
        assert!(!serialized.contains("Always"));
    }
}

#[test]
fn wildcard_defaults_are_distinct_from_resolved_key_exceptions() {
    let rules = policy(
        "redacted = true\nstrict = true\nenv.\"PUBLIC\" = { optional = true, redacted = false }",
        None,
    )
    .unwrap();
    assert_eq!(
        rules.keys.keys().map(String::as_str).collect::<Vec<_>>(),
        vec!["*", "PUBLIC"]
    );
    let defaults = &rules.keys["*"];
    assert!(!defaults.env.required);
    assert!(defaults.env.strict);
    assert!(serde_json::to_value(&defaults).unwrap().get("fs").is_none());
    assert!(defaults.stdout.redacted);
    assert!(!rules.keys["PUBLIC"].env.required);
    assert!(serde_json::to_value(&rules.keys["PUBLIC"])
        .unwrap()
        .get("fs")
        .is_none());
    assert!(!rules.keys["PUBLIC"].stdout.redacted);
}

#[test]
fn wildcard_is_reserved_in_root_and_inactive_file_declarations() {
    for source in ["env.\"*\" = {}", "files.\".env.other\".env.\"*\" = {}"] {
        assert_eq!(
            policy(source, None).unwrap_err().code(),
            "MALFORMED_DOTENV_TOML"
        );
    }
}

#[test]
fn env_policies_omit_default_values() {
    let rules = serde_json::to_value(policy("env.\"HOST\" = {}", None).unwrap()).unwrap();
    for key in ["*", "HOST"] {
        assert!(rules["keys"][key]["env"].get("default").is_none());
    }
}
