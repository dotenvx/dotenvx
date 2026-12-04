use std::collections::HashMap;

use dotenvx_primitives::{evaluate, EvaluateOptions};

#[test]
fn evaluates_command_substitutions() {
    assert_eq!(
        evaluate("HELLO=$(printf World)", &Default::default()).unwrap(),
        "HELLO=World"
    );
    assert_eq!(
        evaluate("VALUE=$(printf 'one\\n')", &Default::default()).unwrap(),
        "VALUE=one"
    );
}

#[test]
fn passes_environment_and_running_values_to_commands() {
    let options = EvaluateOptions {
        process_env: HashMap::from([("GREETING".to_owned(), "Hello ".to_owned())]),
        running_parsed: HashMap::from([("NAME".to_owned(), "World".to_owned())]),
    };

    assert_eq!(
        evaluate("VALUE=$(printf \"$GREETING$NAME\")", &options).unwrap(),
        "VALUE=Hello World"
    );
}

#[test]
fn reports_command_failures_with_a_stable_code() {
    let error = evaluate("VALUE=$(exit 7)", &Default::default()).unwrap_err();
    assert_eq!(error.code(), "COMMAND_SUBSTITUTION_FAILED");
}
