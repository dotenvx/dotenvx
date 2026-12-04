use dotenvx_primitives::{check, policy, storagecheck, storagepolicy};
use std::collections::HashMap;
#[test]
fn same_strict_precedence_for_both_policies() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/strict-inheritance.json")).unwrap();
    for case in cases.as_array().unwrap() {
        let source = case["source"].as_str().unwrap();
        let env = policy(source, None).unwrap();
        let storage = storagepolicy(source, None).unwrap();
        let wildcard = case["wildcard"].as_bool().unwrap();
        let token = case["token"].as_bool().unwrap();
        assert_eq!(env.keys["*"].env.strict, wildcard);
        assert_eq!(storage.keys["*"].storage.strict, wildcard);
        assert_eq!(env.keys["TOKEN"].env.strict, token);
        assert_eq!(storage.keys["TOKEN"].storage.strict, token);
        let values = HashMap::from([("TOKEN".into(), "invalid".into())]);
        assert!(check(&env, &values)
            .errors
            .iter()
            .all(|e| e.strict == token));
        assert!(storagecheck(
            &storage,
            &HashMap::from([("TOKEN".into(), vec!["invalid".into()])])
        )
        .errors
        .iter()
        .all(|e| e.strict == token));
    }
}
#[test]
fn rejects_invalid_key_strictness() {
    for source in [
        "env.\"X\" = { strict = \"true\" }",
        "env.\"X\" = { strict = true, strict = false }",
    ] {
        assert!(policy(source, None).is_err());
        assert!(storagepolicy(source, None).is_err());
    }
}
