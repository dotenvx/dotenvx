use dotenvx_primitives::{check, policy, storagecheck, storagepolicy};
use std::collections::HashMap;
#[test]
fn same_required_precedence_for_both_policies() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/required-inheritance.json")).unwrap();
    for case in cases.as_array().unwrap() {
        let source = case["source"].as_str().unwrap();
        let env = policy(source, None).unwrap();
        let storage = storagepolicy(source, None).unwrap();
        let wildcard = case["wildcard"].as_bool().unwrap();
        let token = case["token"].as_bool().unwrap();
        assert_eq!(env.keys["*"].env.required, wildcard);
        assert_eq!(storage.keys["*"].storage.required, wildcard);
        assert_eq!(env.keys["TOKEN"].env.required, token);
        assert_eq!(storage.keys["TOKEN"].storage.required, token);
        let values = HashMap::new();
        for (errors, code) in [
            (check(&env, &values).errors, "INVALID_ENV"),
            (
                storagecheck(&storage, &HashMap::new()).errors,
                "INVALID_STORAGE",
            ),
        ] {
            assert_eq!(errors.len(), if token { 1 } else { 0 });
            if token {
                assert_eq!(errors[0].code, code);
            }
        }
    }
}
#[test]
fn rejects_invalid_key_requiredness() {
    for source in [
        "env.\"X\" = { required = \"true\" }",
        "env.\"X\" = { required = true, required = false }",
    ] {
        assert!(policy(source, None).is_err());
        assert!(storagepolicy(source, None).is_err());
    }
}
