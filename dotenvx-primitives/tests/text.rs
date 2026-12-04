use dotenvx_primitives::{matches, upsert};

#[test]
fn matches_globs_and_ignored_patterns() {
    assert!(matches(".env.production", &[".env*"], &[]));
    assert!(!matches("README.md", &[".env*"], &[]));
    assert!(matches(
        "DOTENV_PUBLIC_KEY",
        &["DOTENV_*"],
        &["DOTENV_PRIVATE_*"]
    ));
    assert!(!matches(
        "DOTENV_PRIVATE_KEY",
        &["DOTENV_*"],
        &["DOTENV_PRIVATE_*"]
    ));
}

#[test]
fn upserts_missing_and_existing_values() {
    assert_eq!(
        upsert("HELLO=World", "GOODBYE", &["Moon"]).unwrap(),
        "HELLO=World\nGOODBYE=\"Moon\""
    );
    assert_eq!(
        upsert("HELLO=World", "HELLO", &["Moon"]).unwrap(),
        "HELLO=Moon"
    );
    assert_eq!(
        upsert("HELLO=one\nHELLO=two", "HELLO", &["uno", "dos"]).unwrap(),
        "HELLO=uno\nHELLO=dos"
    );
}

#[test]
fn upsert_preserves_formatting_and_line_endings() {
    assert_eq!(
        upsert(
            "export SINGLE='World'\r\nDOUBLE=\"World\"\r\n",
            "SINGLE",
            &["Moon"],
        )
        .unwrap(),
        "export SINGLE='Moon'\r\nDOUBLE=\"World\"\r\n"
    );
}

#[test]
fn upsert_handles_multiline_and_dollar_values() {
    assert_eq!(
        upsert(
            "MULTI=\"one\ntwo\"\nGROUP='$1$2'",
            "MULTI",
            &["three\nfour"],
        )
        .unwrap(),
        "MULTI=\"three\nfour\"\nGROUP='$1$2'"
    );
    assert_eq!(
        upsert("GROUP='$1$2'", "GROUP", &["$bar$baz$paz$1234"]).unwrap(),
        "GROUP='$bar$baz$paz$1234'"
    );
}
