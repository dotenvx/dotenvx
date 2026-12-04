use dotenvx_primitives::{policy, storagepolicy};
#[test]
fn separate_policy_shapes() {
    let source = "env.\"TOKEN\" = { required = true, redacted = true }";
    let env = serde_json::to_value(policy(source, None).unwrap()).unwrap();
    assert!(env["keys"]["TOKEN"].get("env").is_some());
    assert!(env["keys"]["TOKEN"].get("stdout").is_some());
    assert_eq!(env["keys"]["TOKEN"].as_object().unwrap().len(), 2);
    let storage = serde_json::to_value(storagepolicy(source, None).unwrap()).unwrap();
    assert!(storage["keys"]["TOKEN"].get("storage").is_some());
    assert_eq!(storage["keys"]["TOKEN"].as_object().unwrap().len(), 1);
}
