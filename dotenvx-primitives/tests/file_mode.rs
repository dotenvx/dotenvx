use dotenvx_primitives::{policy, storagecheck, storagepolicy};
use serde_json::Value;
use std::collections::HashMap;

#[test]
fn matches_shared_file_mode_fixtures() {
    let fixtures: Value = serde_json::from_str(include_str!("fixtures/file-mode.json")).unwrap();
    for fixture in fixtures.as_array().unwrap() {
        let rules = storagepolicy(
            fixture["source"].as_str().unwrap(),
            fixture["file"].as_str(),
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(rules).unwrap(),
            fixture["expected"],
            "{}",
            fixture["name"]
        );
    }
}

#[test]
fn storage_does_not_change_env_policy() {
    assert_eq!(
        policy("env.\"TOKEN\" = {}", None).unwrap(),
        policy("storage = \"encrypted\"\nenv.\"TOKEN\" = {}", None).unwrap()
    );
}

#[test]
fn requires_one_file_and_valid_storage_syntax() {
    for file in ["", ".env,.env.production", ".env,.env"] {
        assert!(storagepolicy("", Some(file)).is_err());
    }
    for source in [
        "storage = \"op\"",
        "storage = true",
        "storage = \"any\"\nstorage = \"encrypted\"",
        "storage = do\n type \"any\"\n type \"encrypted\"",
        "env.\"X\" = { storage = { required = \"true\" } }",
        "env.\"X\" = { storage = { type = \"any\", type = \"plaintext\" } }",
        "files.\".env.other\".storage = \"unknown\"",
    ] {
        assert!(policy(source, None).is_err(), "{source}");
    }
}

#[test]
fn checks_storage_without_redaction() {
    let rules = storagepolicy("storage = \"encrypted\"\nenv.\"TOKEN\" = { redacted = true }\nenv.\"PORT\" = { storage = \"plaintext\" }", None).unwrap();
    let valid = storagecheck(
        &rules,
        &HashMap::from([
            ("TOKEN".into(), vec!["encrypted:example".into()]),
            ("PORT".into(), vec!["3000".into()]),
        ]),
    );
    assert!(valid.errors.is_empty());
    assert_eq!(valid.checked["TOKEN"], vec!["encrypted:example"]);
    let invalid = storagecheck(
        &rules,
        &HashMap::from([
            ("TOKEN".into(), vec!["secret-value".into()]),
            ("PORT".into(), vec!["encrypted:example".into()]),
        ]),
    );
    assert_eq!(invalid.errors[0].code, "INVALID_STORAGE");
    assert_eq!(invalid.errors[1].code, "INVALID_STORAGE");
    assert!(invalid.errors.iter().all(|error| !error.strict));
    assert!(storagecheck(&rules, &HashMap::new()).errors.is_empty());
}

#[test]
fn storage_accepts_strings_only() {
    for source in [
        "storage = do\n type \"encrypted\"",
        "storage = { type: \"encrypted\" }",
        "env.\"TOKEN\" = { storage = { type = \"encrypted\" } }",
        "files.\".env.other\".storage = do\n type \"encrypted\"",
    ] {
        assert!(policy(source, None).is_err());
        assert!(storagepolicy(source, None).is_err());
    }
    for kind in ["any", "encrypted", "plaintext"] {
        assert!(storagepolicy(&format!("storage = \"{kind}\""), None).is_ok());
    }
}
