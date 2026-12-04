use std::collections::HashMap;

use dotenvx_primitives::{expand, ExpandOptions};

fn map(values: &[(&str, &str)]) -> HashMap<String, String> {
    values
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

#[test]
fn expands_braced_unbraced_and_default_values() {
    let options = ExpandOptions {
        process_env: map(&[("USER", "scott"), ("PASS", "secret")]),
        ..Default::default()
    };
    assert_eq!(
        expand("postgres://${USER}:$PASS@localhost", &options),
        "postgres://scott:secret@localhost"
    );
    assert_eq!(
        expand(
            "HOST=${HOST:-localhost} PORT=${PORT-3000}",
            &Default::default()
        ),
        "HOST=localhost PORT=3000"
    );
}

#[test]
fn distinguishes_missing_and_empty_values() {
    let options = ExpandOptions {
        process_env: map(&[("EMPTY", "")]),
        ..Default::default()
    };
    assert_eq!(
        expand(
            "COLON=${EMPTY:-fallback} NO_COLON=${EMPTY-fallback}",
            &options
        ),
        "COLON=fallback NO_COLON="
    );
    assert_eq!(
        expand(
            "COLON=${EMPTY:+alternate} NO_COLON=${EMPTY+alternate}",
            &options
        ),
        "COLON= NO_COLON=alternate"
    );
}

#[test]
fn supports_alternate_values() {
    let options = ExpandOptions {
        process_env: map(&[("REDIS_URL", "redis://localhost"), ("LOGS", "1")]),
        ..Default::default()
    };
    assert_eq!(
        expand("CACHE=${REDIS_URL:+enabled} LOGS=${LOGS+on}", &options),
        "CACHE=enabled LOGS=on"
    );
}

#[test]
fn applies_overload_precedence() {
    let base = ExpandOptions {
        process_env: map(&[("HELLO", "machine")]),
        running_parsed: map(&[("HELLO", "file")]),
        ..Default::default()
    };
    assert_eq!(expand("$HELLO", &base), "machine");

    let overloaded = ExpandOptions {
        overload: true,
        ..base
    };
    assert_eq!(expand("$HELLO", &overloaded), "file");
}

#[test]
fn preserves_escaped_variables_for_parse_to_unescape() {
    let options = ExpandOptions {
        process_env: map(&[("HELLO", "World")]),
        ..Default::default()
    };
    assert_eq!(expand(r"\$HELLO", &options), r"\$HELLO");
}
