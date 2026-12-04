// TOML policy conformance cases.
use dotenvx_primitives::{check, policy, profile, redact, ProfileOptions};
use std::collections::HashMap;

#[test]
fn default_optional_with_encryption_redaction_and_strict_false() {
    // default optional with encryption and redaction disabled
    let result = policy(r###"env."TOKEN" = {}"###, Some(r###".env"###));
    let rules = result.unwrap();
    let values = HashMap::from([]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
    assert!(serde_json::to_value(&rules.keys[r###"TOKEN"###])
        .unwrap()
        .get("fs")
        .is_none());
    assert!(!rules.keys[r###"TOKEN"###].stdout.redacted);
}

#[test]
fn check_ignores_file_encryption_rules() {
    // check ignores file encryption rules
    let result = policy(r###"env."TOKEN" = {}"###, Some(r###".env"###));
    let rules = result.unwrap();
    let values = HashMap::from([(r###"TOKEN"###.into(), r###"private"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn plaintext_and_public_exception() {
    // plaintext and public exception
    let result = policy(
        r###"env."PORT" = { redacted = false, type = "port" }"###,
        Some(r###".env"###),
    );
    let rules = result.unwrap();
    let values = HashMap::from([(r###"PORT"###.into(), r###"3000"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
    assert!(serde_json::to_value(&rules.keys[r###"PORT"###])
        .unwrap()
        .get("fs")
        .is_none());
    assert!(!rules.keys[r###"PORT"###].stdout.redacted);
}

#[test]
fn strict_diagnostic() {
    // strict diagnostic
    let result = policy(
        r###"strict = true
env."PORT" = { type = "port" }"###,
        Some(r###".env"###),
    );
    let rules = result.unwrap();
    let values = HashMap::from([(r###"PORT"###.into(), r###"70000"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![(r###"PORT"###, r###"INVALID_ENV"###, true)];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn integer_enum_numeric_equality() {
    // integer enum numeric equality
    let result = policy(
        r###"env."N" = { type = "integer", enum = [1, 2] }"###,
        Some(r###".env"###),
    );
    let rules = result.unwrap();
    let values = HashMap::from([(r###"N"###.into(), r###"+001"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn large_integer_range() {
    // large integer range
    let result = policy(
        r###"env."N" = { type = "integer", min = 9007199254740993 }"###,
        Some(r###".env"###),
    );
    let rules = result.unwrap();
    let values = HashMap::from([(r###"N"###.into(), r###"9007199254740992"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![(r###"N"###, r###"INVALID_ENV"###, false)];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn invalid_boolean() {
    // invalid boolean
    let result = policy(
        r###"env."VALUE" = { type = "boolean" }"###,
        Some(r###".env"###),
    );
    let rules = result.unwrap();
    let values = HashMap::from([(r###"VALUE"###.into(), r###"yes"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![(r###"VALUE"###, r###"INVALID_ENV"###, false)];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn invalid_url() {
    // invalid url
    let result = policy(r###"env."VALUE" = { type = "url" }"###, Some(r###".env"###));
    let rules = result.unwrap();
    let values = HashMap::from([(r###"VALUE"###.into(), r###"bad"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![(r###"VALUE"###, r###"INVALID_ENV"###, false)];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn invalid_email() {
    // invalid email
    let result = policy(
        r###"env."VALUE" = { type = "email" }"###,
        Some(r###".env"###),
    );
    let rules = result.unwrap();
    let values = HashMap::from([(r###"VALUE"###.into(), r###"bad"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![(r###"VALUE"###, r###"INVALID_ENV"###, false)];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn invalid_ip() {
    // invalid ip
    let result = policy(r###"env."VALUE" = { type = "ip" }"###, Some(r###".env"###));
    let rules = result.unwrap();
    let values = HashMap::from([(r###"VALUE"###.into(), r###"999.1.1.1"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![(r###"VALUE"###, r###"INVALID_ENV"###, false)];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn invalid_integer() {
    // invalid integer
    let result = policy(
        r###"env."VALUE" = { type = "integer" }"###,
        Some(r###".env"###),
    );
    let rules = result.unwrap();
    let values = HashMap::from([(r###"VALUE"###.into(), r###"1.5"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![(r###"VALUE"###, r###"INVALID_ENV"###, false)];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn valid_boolean() {
    // valid boolean
    let result = policy(
        r###"env."VALUE" = { type = "boolean" }"###,
        Some(r###".env"###),
    );
    let rules = result.unwrap();
    let values = HashMap::from([(r###"VALUE"###.into(), r###"false"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn valid_url() {
    // valid url
    let result = policy(r###"env."VALUE" = { type = "url" }"###, Some(r###".env"###));
    let rules = result.unwrap();
    let values = HashMap::from([(r###"VALUE"###.into(), r###"https://example.com"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn valid_email() {
    // valid email
    let result = policy(
        r###"env."VALUE" = { type = "email" }"###,
        Some(r###".env"###),
    );
    let rules = result.unwrap();
    let values = HashMap::from([(r###"VALUE"###.into(), r###"me@example.com"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn valid_ip() {
    // valid ip
    let result = policy(r###"env."VALUE" = { type = "ip" }"###, Some(r###".env"###));
    let rules = result.unwrap();
    let values = HashMap::from([(r###"VALUE"###.into(), r###"::1"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn optional_blank() {
    // optional blank
    let result = policy(
        r###"env."VALUE" = { optional = true, type = "integer" }"###,
        Some(r###".env"###),
    );
    let rules = result.unwrap();
    let values = HashMap::from([(r###"VALUE"###.into(), r###""###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn exact_normalized_file_selection() {
    // exact normalized file selection
    let result = policy(
        r###"env."VALUE" = {}
files."./.env.production".env."VALUE" = {}"###,
        Some(r###".env.production"###),
    );
    let rules = result.unwrap();
    let values = HashMap::from([(r###"VALUE"###.into(), r###"plain"###.into())]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn file_blocks_do_not_select_inputs() {
    // file blocks do not select inputs
    let result = policy(
        r###"files.".env.production".env."VALUE" = {}"###,
        Some(r###".env"###),
    );
    let rules = result.unwrap();
    let values = HashMap::from([]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn combined_conflicting_inherited_bounds_fail_policy_generation() {
    // combined conflicting inherited bounds fail policy generation
    let result = policy(
        r###"files.".env.a".env."N" = { type = "integer", min = 5 }
files.".env.b".strict = true
files.".env.b".env."N" = { type = "integer", max = 3 }"###,
        Some(r###".env.a,.env.b"###),
    );
    assert_eq!(result.unwrap_err().code(), "MALFORMED_DOTENV_TOML");
}

#[test]
fn inactive_semantic_errors_still_fail() {
    // inactive semantic errors still fail
    let result = policy(
        r###"files.".env.unselected".env."N" = { type = "boolean", min = 1 }"###,
        Some(r###".env"###),
    );
    assert_eq!(result.unwrap_err().code(), "MALFORMED_DOTENV_TOML");
}

#[test]
fn duplicate_declaration() {
    // duplicate declaration
    let result = policy(
        r###"env."X" = {}
env."X" = {}"###,
        Some(r###".env"###),
    );
    assert_eq!(result.unwrap_err().code(), "MALFORMED_DOTENV_TOML");
}

#[test]
fn unknown_syntax() {
    // unknown syntax
    let result = policy(r###"system = "oops""###, Some(r###".env"###));
    assert_eq!(result.unwrap_err().code(), "MALFORMED_DOTENV_TOML");
}

#[test]
fn duplicate_alias() {
    // duplicate alias
    let result = policy(
        r###"env."X" = { required = true, optional = false }"###,
        Some(r###".env"###),
    );
    assert_eq!(result.unwrap_err().code(), "MALFORMED_DOTENV_TOML");
}

#[test]
fn normalized_duplicate_files() {
    // normalized duplicate files
    let result = policy(
        r###"files.".env" = {}
files."./.env" = {}"###,
        Some(r###".env"###),
    );
    assert_eq!(result.unwrap_err().code(), "MALFORMED_DOTENV_TOML");
}

#[test]
fn glob_rejected() {
    // glob rejected
    let result = policy(r###"files.".env.*" = {}"###, Some(r###".env"###));
    assert_eq!(result.unwrap_err().code(), "MALFORMED_DOTENV_TOML");
}

#[test]
fn aliases_comments_and_crlf() {
    // aliases comments and CRLF
    let result = policy(
        r###"# hi
env."X" = { optional = true, redact = false }
"###,
        Some(r###".env"###),
    );
    let rules = result.unwrap();
    let values = HashMap::from([]);
    let result = check(&rules, &values);
    let expected: Vec<(&str, &str, bool)> = vec![];
    assert_eq!(
        result
            .errors
            .iter()
            .map(|e| (e.key.as_str(), e.code.as_str(), e.strict))
            .collect::<Vec<_>>(),
        expected
    );
    assert!(serde_json::to_value(&rules.keys[r###"X"###])
        .unwrap()
        .get("fs")
        .is_none());
    assert!(!rules.keys[r###"X"###].stdout.redacted);
}

#[test]
fn profile_precedence_and_normalization() {
    let source = "profiles.\"development\" = ['.env.local', '.env', './.env']\nprofiles.\"production\" = ['.env.production']\nprofiles.\"empty\" = []";
    let mut options = ProfileOptions::default();
    assert_eq!(profile(source, &options).unwrap(), ".env.local,.env");
    options
        .process_env
        .insert("NODE_ENV".into(), "production".into());
    assert_eq!(profile(source, &options).unwrap(), ".env.production");
    options
        .process_env
        .insert("DOTENV_F".into(), "./.env,.env".into());
    assert_eq!(profile(source, &options).unwrap(), "./.env");
    options.profile = Some("empty".into());
    assert_eq!(profile(source, &options).unwrap(), "");
    options.f = Some(".env.explicit".into());
    assert_eq!(profile(source, &options).unwrap(), ".env.explicit");
    options.f = Some("".into());
    assert_eq!(profile(source, &options).unwrap(), "");
}

#[test]
fn rejects_invalid_inactive_declarations_and_syntax() {
    for source in [
        "env.\"X\" = { encypted = false }",
        "env.\"X\" = { required = true, optional = false }",
        "env.\"X\" = { enum = [] }",
        "env.\"X\" = { type = 'integer', enum = ['1.5'] }",
        "strict = true\nstrict = false",
        "files.\".env\" = {}\nfiles.\"./.env\" = {}",
        "files.\".env.inactive\".env.\"X\" = { min = 9, max = 2 }",
        "profiles.\"other\" = ['.env.*']",
        "env.\"X\" = { min = -1 }",
        "env.\"X\" = { type = 'boolean', min = 1 }",
        "env.\"X\" = { type = 'port', min = 65536 }",
        "env 'X' env 'Y'",
    ] {
        assert_eq!(
            policy(source, Some("")).unwrap_err().code(),
            "MALFORMED_DOTENV_TOML",
            "{source}"
        );
        assert!(
            profile(source, &ProfileOptions::default()).is_err(),
            "{source}"
        );
    }
}

#[test]
fn overlap_redaction_and_public_values() {
    assert_eq!(redact("ababa", &["aba", "bab"]), "[REDACTED]");
    assert_eq!(redact("aaaa", &["aa"]), "[REDACTED]");
    assert_eq!(
        redact("abcabc", &["abc", "abc", ""]),
        "[REDACTED][REDACTED]"
    );
    assert_eq!(redact("x🔑秘密y", &["🔑秘", "秘密"]), "x[REDACTED]y");
    let rules = policy("env.\"TOKEN\" = { redacted = true }\nenv.\"EMPTY\" = { optional = true, redacted = true }\nenv.\"PUBLIC\" = { redacted = false }", None).unwrap();
    let values = HashMap::from([
        ("TOKEN".into(), "secret".into()),
        ("PUBLIC".into(), "url/secret".into()),
        ("EMPTY".into(), "".into()),
    ]);
    let result = check(&rules, &values);
    assert_eq!(result.checked["PUBLIC"], "url/[REDACTED]");
    assert_eq!(result.checked["EMPTY"], "[REDACTED]");
    assert_eq!(values["TOKEN"], "secret");
}

#[test]
fn file_overlay_order_and_combined_validation() {
    let source = "env.\"X\" = { min = 1 }\nfiles.\".env.a\".strict = true\nfiles.\".env.a\".env.\"X\" = { min = 5 }\nfiles.\".env.b\".strict = false\nfiles.\".env.b\".env.\"X\" = { max = 3 }";
    assert!(policy(source, Some(".env.a,.env.b")).is_err());
    let rules = policy(source, Some(".env.a")).unwrap();
    assert!(rules.keys["X"].env.strict);
    assert_eq!(rules.keys["X"].env.min.as_deref(), Some("5"));
}

#[test]
fn syntax_error_location() {
    let error = policy("env.\"X\" = {}\r\nenv.\"Y\" = { wat = true }", None).unwrap_err();
    assert_eq!(error.location.unwrap().start.line, 2);
}

#[test]
fn profile_full_precedence_matrix() {
    let source = (0..8)
        .map(|n| format!("profiles.\"p{n}\" = ['.env.p{n}']"))
        .collect::<Vec<_>>()
        .join("\n");
    let keys = [
        "DOTENV_FILE",
        "DOTENV_PATH",
        "DOTENV_F",
        "DOTENV_ENV",
        "APP_ENV",
        "RAILS_ENV",
        "RACK_ENV",
        "MIX_ENV",
        "NODE_ENV",
    ];
    for higher in 0..11 {
        for lower in higher + 1..11 {
            let mut options = ProfileOptions::default();
            let mut expected = String::new();
            for index in [lower, higher] {
                expected = match index {
                    0 => {
                        options.f = Some(".env.explicit".into());
                        ".env.explicit".into()
                    }
                    1 => {
                        options.profile = Some("p0".into());
                        ".env.p0".into()
                    }
                    2..=4 => {
                        let file = format!(".env.alias{index}");
                        options
                            .process_env
                            .insert(keys[index - 2].into(), file.clone());
                        file
                    }
                    _ => {
                        options
                            .process_env
                            .insert(keys[index - 2].into(), format!("p{}", index - 4));
                        format!(".env.p{}", index - 4)
                    }
                };
            }
            assert_eq!(
                profile(&source, &options).unwrap(),
                expected,
                "{higher} vs {lower}"
            );
        }
    }
}

#[test]
fn validation_matches_node_edge_cases() {
    for (kind, good, bad) in [
        ("ip", "fe80::1%eth0", "fe80::1%eth_0"),
        ("email", "a+b@example.com", "K@example.com"),
        ("url", "mailto:a@example.com", "http://[broken"),
        (
            "integer",
            "+999999999999999999999999999999999999999999",
            "1.0",
        ),
    ] {
        let rules = policy(&format!("env.\"X\" = {{ type = '{kind}' }}"), None).unwrap();
        assert!(
            check(&rules, &HashMap::from([("X".into(), good.into())]))
                .errors
                .is_empty(),
            "{kind}: {good}"
        );
        assert!(
            !check(&rules, &HashMap::from([("X".into(), bad.into())]))
                .errors
                .is_empty(),
            "{kind}: {bad}"
        );
    }
    let rules = policy("env.\"X\" = { min = 2, max = 2 }", None).unwrap();
    assert!(check(&rules, &HashMap::from([("X".into(), "😀a".into())]))
        .errors
        .is_empty());
    let rules = policy(
        "env.\"X\" = { type = 'integer', min = '+09007199254740993' }",
        None,
    )
    .unwrap();
    assert_eq!(rules.keys["X"].env.min.as_deref(), Some("9007199254740993"));
}

#[test]
fn whitespace_matches_javascript() {
    let rules = policy("env.\"X\" = { type = 'integer' }", None).unwrap();
    assert!(check(
        &rules,
        &HashMap::from([("X".into(), "\u{feff}42\u{feff}".into())])
    )
    .errors
    .is_empty());
    assert_eq!(
        check(&rules, &HashMap::from([("X".into(), "\u{85}".into())])).errors[0].code,
        "INVALID_ENV"
    );
}

#[test]
fn root_redacted_with_key_and_file_overrides() {
    for redacted in [false, true] {
        let source = format!("redacted = {redacted}\nenv.\"DEFAULT\" = {{}}\nenv.\"OVERRIDE\".redacted = {}\nfiles.\".env.production\".env.\"SCOPED\" = {{}}\nfiles.\".env.production\".env.\"DEFAULT\".redacted = {}", !redacted, !redacted);
        let base = policy(&source, None).unwrap();
        assert!(serde_json::to_value(&base.keys["DEFAULT"])
            .unwrap()
            .get("fs")
            .is_none());
        assert_eq!(base.keys["DEFAULT"].stdout.redacted, redacted);
        assert!(serde_json::to_value(&base.keys["OVERRIDE"])
            .unwrap()
            .get("fs")
            .is_none());
        assert_eq!(base.keys["OVERRIDE"].stdout.redacted, !redacted);
        let selected = policy(&source, Some(".env.production")).unwrap();
        assert!(serde_json::to_value(&selected.keys["SCOPED"])
            .unwrap()
            .get("fs")
            .is_none());
        assert_eq!(selected.keys["SCOPED"].stdout.redacted, redacted);
        assert_eq!(selected.keys["DEFAULT"].stdout.redacted, !redacted);
        assert!(serde_json::to_value(&selected.keys["DEFAULT"])
            .unwrap()
            .get("fs")
            .is_none());
        assert_eq!(
            profile(&source, &ProfileOptions::default()).unwrap(),
            ".env"
        );
    }
}

#[test]
fn root_settings_preserve_omitted_defaults_and_reject_invalid_settings() {
    let rules = policy("env.\"TOKEN\" = {}", None).unwrap();
    assert!(serde_json::to_value(&rules.keys["TOKEN"])
        .unwrap()
        .get("fs")
        .is_none());
    assert!(!rules.keys["TOKEN"].stdout.redacted);
    for name in ["redacted", "encrypted"] {
        for source in [
            format!("{name} = true\n{name} = false"),
            format!("{name} = \"true\""),
            format!("{name} = \"invalid\""),
            format!("files.\".env\".{name} = true"),
        ] {
            assert_eq!(
                policy(&source, None).unwrap_err().code(),
                "MALFORMED_DOTENV_TOML"
            );
            assert_eq!(
                profile(&source, &ProfileOptions::default())
                    .unwrap_err()
                    .code(),
                "MALFORMED_DOTENV_TOML"
            );
        }
    }
}

#[test]
fn strict_and_root_defaults_are_false_unless_enabled() {
    let source = "env.\"TOKEN\" = {}\nfiles.\".env.production\".env.\"SCOPED\" = {}";
    let rules = policy(source, Some(".env.production")).unwrap();
    for key in ["TOKEN", "SCOPED"] {
        assert!(!rules.keys[key].env.strict);
        assert!(serde_json::to_value(&rules.keys[key])
            .unwrap()
            .get("fs")
            .is_none());
        assert!(!rules.keys[key].stdout.redacted);
        assert!(!rules.keys[key].env.required);
    }
    let source = "strict = true\nredacted = true\nenv.\"TOKEN\" = {}\nfiles.\".env.production\".strict = false\nfiles.\".env.production\".env.\"SCOPED\" = {}";
    let rules = policy(source, None).unwrap();
    assert!(rules.keys["TOKEN"].env.strict);
    assert!(rules.keys["TOKEN"].stdout.redacted);
    assert!(serde_json::to_value(&rules.keys["TOKEN"])
        .unwrap()
        .get("fs")
        .is_none());
    let rules = policy(source, Some(".env.production")).unwrap();
    assert!(!rules.keys["SCOPED"].env.strict);
    assert!(rules.keys["SCOPED"].stdout.redacted);
    assert!(serde_json::to_value(&rules.keys["SCOPED"])
        .unwrap()
        .get("fs")
        .is_none());
}

#[test]
fn obsolete_encryption_settings_reject_all_values() {
    for value in [true, false] {
        for alias in ["encrypted", "encrypt", "encypted"] {
            assert_eq!(
                policy(&format!("env.\"TOKEN\".{alias} = {value}"), None)
                    .unwrap_err()
                    .code(),
                "MALFORMED_DOTENV_TOML"
            );
        }
    }
    for value in [
        "\"always\"",
        "'always'",
        "always",
        "\"true\"",
        "\"false\"",
        "1",
        "null",
    ] {
        let mut sources = vec![
            format!("encrypted = {value}"),
            format!("files.\".env.other\".env.\"TOKEN\".encrypted = {value}"),
        ];
        for alias in ["encrypted", "encrypt", "encypted"] {
            sources.push(format!("env.\"TOKEN\".{alias} = {value}"));
        }
        for source in sources {
            assert_eq!(
                policy(&source, None).unwrap_err().code(),
                "MALFORMED_DOTENV_TOML"
            );
            assert_eq!(
                profile(&source, &ProfileOptions::default())
                    .unwrap_err()
                    .code(),
                "MALFORMED_DOTENV_TOML"
            );
        }
    }
}

#[test]
fn obsolete_encrypted_settings_are_rejected() {
    for value in ["true", "false"] {
        let mut sources = vec![format!("encrypted = {value}")];
        for name in ["encrypted", "encrypt", "encypted"] {
            sources.push(format!("env.\"TOKEN\".{name} = {value}"));
            sources.push(format!("files.\".env\".env.\"TOKEN\".{name} = {value}"));
        }
        for source in sources {
            assert_eq!(
                policy(&source, None).unwrap_err().code(),
                "MALFORMED_DOTENV_TOML"
            );
        }
    }
    assert!(policy(
        "storage = \"encrypted\"\nenv.\"TOKEN\" = { storage = \"plaintext\" }",
        None
    )
    .is_ok());
}
