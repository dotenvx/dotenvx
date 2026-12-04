use dotenvx_primitives::{check, policy, Policy, ValueType};
use std::collections::HashMap;

#[test]
fn undeclared_values_inherit_required_and_strict() {
    for strict in [false, true] {
        let mut rules = policy(
            &format!("strict = {strict}\nenv.\"NAMED\".optional = true"),
            None,
        )
        .unwrap();
        assert!(
            check(&rules, &HashMap::from([("UNKNOWN".into(), "".into())]))
                .errors
                .is_empty()
        );
        rules.keys.get_mut("*").unwrap().env.required = true;
        let result = check(
            &rules,
            &HashMap::from([
                ("UNKNOWN".into(), "  ".into()),
                ("GOOD".into(), "value".into()),
            ]),
        );
        assert_eq!(result.errors.len(), 1);
        let error = &result.errors[0];
        assert_eq!(error.key, "UNKNOWN");
        assert_eq!(error.code, "INVALID_ENV");
        assert_eq!(error.strict, strict);
        assert!(check(&rules, &HashMap::new()).errors.is_empty());
    }
}

#[test]
fn selected_file_strictness_supplies_wildcard_default() {
    let mut rules = policy(
        "strict = true\nfiles.\".env.production\".strict = false",
        Some(".env.production"),
    )
    .unwrap();
    rules.keys.get_mut("*").unwrap().env.required = true;
    assert!(!check(&rules, &HashMap::from([("UNKNOWN".into(), "".into())])).errors[0].strict);
}

#[test]
fn wildcard_types_apply_and_named_rules_override_defaults() {
    let mut rules = policy("strict = true\nenv.\"NAMED\" = { optional = true }", None).unwrap();
    rules.keys.get_mut("*").unwrap().env.r#type = ValueType::Integer;
    rules.keys.get_mut("NAMED").unwrap().env.strict = false;
    let result = check(
        &rules,
        &HashMap::from([
            ("UNKNOWN".into(), "bad".into()),
            ("NAMED".into(), "valid-string".into()),
        ]),
    );
    assert_eq!(result.errors.len(), 1);
    assert_eq!(result.errors[0].key, "UNKNOWN");
    assert_eq!(result.errors[0].code, "INVALID_ENV");
    assert!(result.errors[0].strict);
    rules.keys.get_mut("*").unwrap().env.required = false;
    let values = HashMap::from([("UNKNOWN".into(), "".into())]);
    assert!(check(&rules, &values).errors.is_empty());
    assert!(check(&Policy::default(), &values).errors.is_empty());
}

#[test]
fn named_keys_are_optional_unless_explicitly_required() {
    for strict in [false, true] {
        let rules = policy(&format!("strict = {strict}\nenv.\"OPTIONAL\" = {{}}\nenv.\"REQUIRED\".required = true\nenv.\"ALSO_REQUIRED\".optional = false"), None).unwrap();
        for values in [
            HashMap::new(),
            HashMap::from([
                ("OPTIONAL".into(), "".into()),
                ("UNKNOWN".into(), " ".into()),
                ("REQUIRED".into(), "".into()),
                ("ALSO_REQUIRED".into(), "".into()),
            ]),
        ] {
            let result = check(&rules, &values);
            assert_eq!(
                result
                    .errors
                    .iter()
                    .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
                    .collect::<Vec<_>>(),
                vec![
                    ("REQUIRED", "INVALID_ENV", strict),
                    ("ALSO_REQUIRED", "INVALID_ENV", strict)
                ]
            );
        }
    }
}
