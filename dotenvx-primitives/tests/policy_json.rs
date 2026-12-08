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
