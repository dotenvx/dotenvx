use dotenvx_primitives::{check, policy, Policy};
use std::collections::HashMap;

#[test]
fn root_redaction_protects_declared_and_undeclared_values() {
    for source in ["redacted = true", "redacted = true\nenv.\"TOKEN\" = {}"] {
        let mut rules = policy(source, None).unwrap();
        rules.keys.get_mut("*").unwrap().env.required = false;
        let values = HashMap::from([
            ("TOKEN".into(), "declared-secret".into()),
            ("DATABASE_URL".into(), "postgres://password@host/db".into()),
            ("EMPTY".into(), "".into()),
        ]);
        let result = check(&rules, &values);
        assert!(result.errors.is_empty());
        for key in values.keys() {
            assert_eq!(result.checked[key], "[REDACTED]");
        }
        assert_eq!(values["DATABASE_URL"], "postgres://password@host/db");
        assert!(
            check(&policy("redacted = true", None).unwrap(), &HashMap::new())
                .errors
                .is_empty()
        );
    }
}

#[test]
fn public_override_masks_secrets_from_undeclared_keys() {
    let rules = policy(
        "redacted = true\nenv.\"PUBLIC\" = { redacted = false }",
        None,
    )
    .unwrap();
    let result = check(
        &rules,
        &HashMap::from([
            ("UNKNOWN".into(), "private-token".into()),
            ("PUBLIC".into(), "prefix private-token suffix".into()),
        ]),
    );
    assert!(result.errors.is_empty());
    assert_eq!(result.checked["UNKNOWN"], "[REDACTED]");
    assert_eq!(result.checked["PUBLIC"], "prefix [REDACTED] suffix");
}

#[test]
fn false_or_absent_defaults_preserve_public_values_and_named_rules_win() {
    for source in ["", "redacted = false"] {
        let mut rules = policy(&format!("{source}\nenv.TOKEN.redacted = true"), None).unwrap();
        rules.keys.get_mut("*").unwrap().env.required = false;
        let result = check(
            &rules,
            &HashMap::from([
                ("TOKEN".into(), "private".into()),
                ("UNKNOWN".into(), "visible".into()),
                ("EMPTY".into(), "".into()),
            ]),
        );
        assert!(result.errors.is_empty());
        assert_eq!(result.checked["TOKEN"], "[REDACTED]");
        assert_eq!(result.checked["UNKNOWN"], "visible");
        assert_eq!(result.checked["EMPTY"], "");
    }
    assert_eq!(
        check(
            &Policy::default(),
            &HashMap::from([("UNKNOWN".into(), "visible".into())])
        )
        .checked["UNKNOWN"],
        "visible"
    );
}
