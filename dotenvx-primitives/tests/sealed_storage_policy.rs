use dotenvx_primitives::{sealed, storagepolicy};

#[test]
fn sealed_matches_shared_storage_policy_cases() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/sealed-storage-policy.json")).unwrap();
    for case in cases.as_array().unwrap() {
        let content = case["content"].as_str().unwrap();
        let actual = if let Some(source) = case["source"].as_str() {
            let rules = storagepolicy(source, case["file"].as_str()).unwrap();
            sealed(content, Some(&rules))
        } else {
            sealed(content, None)
        };
        assert_eq!(
            actual,
            case["sealed"].as_bool().unwrap(),
            "{}",
            case["name"]
        );
    }
}
