use std::collections::HashMap;

use dotenvx_primitives::{evaluate, EvaluateOptions};

#[test]
fn evaluate_supports_multiple_substitutions() {
    assert_eq!(
        evaluate(
            "VALUE=$(printf one)-$(printf two)",
            &EvaluateOptions::default()
        )
        .unwrap(),
        "VALUE=one-two"
    );
}

#[test]
fn evaluate_running_values_override_process_environment() {
    let result = evaluate(
        "VALUE=$(printf \"$HELLO\")",
        &EvaluateOptions {
            process_env: HashMap::from([("HELLO".to_owned(), "machine".to_owned())]),
            running_parsed: HashMap::from([("HELLO".to_owned(), "file".to_owned())]),
        },
    )
    .unwrap();

    assert_eq!(result, "VALUE=file");
}
