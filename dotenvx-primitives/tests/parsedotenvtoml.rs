use dotenvx_primitives::parsedotenvtoml;

#[test]
fn returns_declared_keys_with_empty_values() {
    let parsed = parsedotenvtoml("strict = true\nenv.\"PORT\" = { type = \"port\", required = true }\nenv.\"TOKEN\" = { redacted = true }", None).unwrap();
    assert_eq!(
        parsed.keys().map(String::as_str).collect::<Vec<_>>(),
        vec!["PORT", "TOKEN"]
    );
    assert!(parsed.values().all(String::is_empty));
    assert!(parsedotenvtoml("", None).unwrap().is_empty());
}

#[test]
fn respects_selected_files_and_rejects_invalid_source() {
    let source = "env.\"ROOT\" = {}\nfiles.\".env\".env.\"LOCAL\" = {}\nfiles.\".env.production\".env.\"PRODUCTION\" = {}";
    for (file, expected) in [
        (None, vec!["ROOT", "LOCAL"]),
        (Some(".env.production"), vec!["ROOT", "PRODUCTION"]),
        (
            Some(".env,.env.production"),
            vec!["ROOT", "PRODUCTION", "LOCAL"],
        ),
        (Some(""), vec!["ROOT"]),
    ] {
        let parsed = parsedotenvtoml(source, file).unwrap();
        assert_eq!(
            parsed.keys().map(String::as_str).collect::<Vec<_>>(),
            expected
        );
    }
    assert!(parsedotenvtoml("env.\"TOKEN\" = { unknown = true }", None).is_err());
}

#[test]
fn rejects_default_options() {
    for source in [
        r#"env."HOST" = { default = "localhost" }"#,
        r#"default "localhost""#,
        "files.\".env\".env.\"HOST\" = { default = \"localhost\" }",
    ] {
        assert!(parsedotenvtoml(source, None).is_err());
    }
}
