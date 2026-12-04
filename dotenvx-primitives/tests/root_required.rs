use dotenvx_primitives::{check, policy, profile, ProfileOptions};
use std::collections::HashMap;

#[test]
fn root_required_defaults_apply_regardless_of_position_with_key_exceptions() {
    for required in [false, true] {
        let source = format!("env.\"EARLY\" = {{}}\nrequired = {required}\nenv.\"EXCEPTION\".required = {}\nenv.\"ALIAS\" = {{ optional = {required} }}\nfiles.\".env.production\".env.\"SCOPED\" = {{}}", !required);
        let rules = policy(&source, Some(".env.production")).unwrap();
        for key in ["*", "EARLY", "SCOPED"] {
            assert_eq!(rules.keys[key].env.required, required);
        }
        for key in ["EXCEPTION", "ALIAS"] {
            assert_eq!(rules.keys[key].env.required, !required);
        }
        assert_eq!(
            profile(&source, &ProfileOptions::default()).unwrap(),
            ".env"
        );
    }
}

#[test]
fn root_required_checks_declared_and_supplied_undeclared_keys() {
    let rules = policy("required = true\nstrict = true\nenv.\"TOKEN\" = {}\nenv.\"OPTIONAL\" = { optional = true }", None).unwrap();
    for token in [None, Some(""), Some("  ")] {
        let mut values = HashMap::from([
            ("UNKNOWN".into(), "".into()),
            ("OPTIONAL".into(), "".into()),
        ]);
        if let Some(token) = token {
            values.insert("TOKEN".into(), token.into());
        }
        let result = check(&rules, &values);
        assert_eq!(
            result
                .errors
                .iter()
                .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
                .collect::<Vec<_>>(),
            vec![
                ("TOKEN", "INVALID_ENV", true),
                ("UNKNOWN", "INVALID_ENV", true)
            ]
        );
    }
    assert!(check(
        &rules,
        &HashMap::from([
            ("TOKEN".into(), "set".into()),
            ("UNKNOWN".into(), "set".into())
        ])
    )
    .errors
    .is_empty());
    assert!(
        check(&policy("required = true", None).unwrap(), &HashMap::new())
            .errors
            .is_empty()
    );
}

#[test]
fn file_required_options_retain_precedence() {
    let source = "required = true\nenv.\"TOKEN\" = {}\nfiles.\".env.high\".env.\"TOKEN\" = { optional = true }\nfiles.\".env.low\".env.\"TOKEN\" = { required = true }";
    assert!(
        !policy(source, Some(".env.high,.env.low")).unwrap().keys["TOKEN"]
            .env
            .required
    );
    assert!(
        policy(source, Some(".env.low,.env.high")).unwrap().keys["TOKEN"]
            .env
            .required
    );
}

#[test]
fn root_required_rejects_duplicates_and_nonbooleans() {
    for source in [
        "required = true\nrequired = false",
        "required = \"true\"",
        "required = 1",
        "required = always",
        "files.\".env.other\".required = true\nfiles.\".env.other\".required = false",
    ] {
        assert_eq!(
            policy(source, None).unwrap_err().code(),
            "MALFORMED_DOTENV_TOML"
        );
        assert_eq!(
            profile(source, &ProfileOptions::default())
                .unwrap_err()
                .code(),
            "MALFORMED_DOTENV_TOML"
        );
    }
}
