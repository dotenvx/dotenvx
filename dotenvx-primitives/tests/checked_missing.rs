use dotenvx_primitives::{check, policy};
use std::collections::HashMap;

#[test]
fn checked_contains_only_supplied_values() {
    let rules = policy("env.\"REQUIRED\" = { required = true }\nenv.\"OPTIONAL\" = {}\nenv.\"EMPTY\" = {}\nenv.\"SECRET\" = { redacted = true }", None).unwrap();
    let env = HashMap::from([
        ("EMPTY".into(), "".into()),
        ("SECRET".into(), "secret-value".into()),
        ("EXTRA".into(), "visible".into()),
    ]);
    let before = env.clone();
    let result = check(&rules, &env);
    assert!(!result.checked.contains_key("REQUIRED"));
    assert!(!result.checked.contains_key("OPTIONAL"));
    assert_eq!(result.checked["EMPTY"], "");
    assert_eq!(result.checked["SECRET"], "[REDACTED]");
    assert_eq!(result.checked["EXTRA"], "visible");
    assert!(!result.checked.contains_key("*"));
    assert_eq!(result.errors.len(), 1);
    assert_eq!(result.errors[0].code, "INVALID_ENV");
    assert_eq!(env, before);
}
