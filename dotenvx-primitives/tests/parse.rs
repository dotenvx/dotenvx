use std::collections::HashMap;

use dotenvx_primitives::{parse, parsearrays, ParseOptions};

const PRIVATE: &str = "a4547dcd9d3429615a3649bb79e87edb62ee6a74b007075e9141ae44f5fb412c";
const PUBLIC: &str = "03da6adce70a0e5b1b518357e8b5ecc9d85e79284908b4a87ed0c9974bcae60fa4";
const ENCRYPTED_WORLD: &str = "encrypted:BE9Y7LKANx77X1pv1HnEoil93fPa5c9rpL/1ps48uaRT9zM8VR6mHx9yM+HktKdsPGIZELuZ7rr2mn1gScsmWitppAgE/1lVprNYBCqiYeaTcKXjDUXU5LfsEsflnAsDhT/kWG1l";

#[test]
fn parses_and_progressively_expands_values() {
    let result = parse(
        "A=file\nB=$A\nC=${MACHINE:-fallback}\nLITERAL='$A'",
        &ParseOptions {
            process_env: HashMap::from([("MACHINE".to_owned(), "machine".to_owned())]),
            ..Default::default()
        },
    );

    assert_eq!(result.parsed["A"], "file");
    assert_eq!(result.parsed["B"], "file");
    assert_eq!(result.parsed["C"], "machine");
    assert_eq!(result.parsed["LITERAL"], "$A");
    assert!(result.errors.is_empty());
}

#[test]
fn respects_existing_environment_and_overload() {
    let options = ParseOptions {
        process_env: HashMap::from([("HELLO".to_owned(), "machine".to_owned())]),
        ..Default::default()
    };
    let result = parse("HELLO=file\nNEW=value", &options);
    assert_eq!(result.parsed["HELLO"], "machine");
    assert_eq!(result.existed["HELLO"], "machine");
    assert_eq!(result.injected["NEW"], "value");

    let overloaded = parse(
        "HELLO=file",
        &ParseOptions {
            overload: true,
            ..options
        },
    );
    assert_eq!(overloaded.parsed["HELLO"], "file");
    assert_eq!(overloaded.injected["HELLO"], "file");
}

#[test]
fn decrypts_with_a_keyring() {
    let src = format!("DOTENV_PUBLIC_KEY={PUBLIC}\nHELLO={ENCRYPTED_WORLD}");
    let result = parse(
        &src,
        &ParseOptions {
            ring: HashMap::from([(PUBLIC.to_owned(), PRIVATE.to_owned())]),
            ..Default::default()
        },
    );
    assert_eq!(result.parsed["HELLO"], "World");
    assert!(result.errors.is_empty());
}

#[test]
fn reports_unresolved_ciphertext_once_per_source() {
    let src =
        format!("DOTENV_PUBLIC_KEY={PUBLIC}\nHELLO={ENCRYPTED_WORLD}\nOTHER={ENCRYPTED_WORLD}");
    let result = parse(&src, &Default::default());

    assert_eq!(result.parsed["HELLO"], ENCRYPTED_WORLD);
    assert_eq!(result.errors.len(), 1);
    assert_eq!(result.errors[0].code(), "DECRYPTION_FAILED");
    assert_eq!(
        result.errors[0].to_string(),
        "[DECRYPTION_FAILED] could not decrypt HELLO, OTHER"
    );
}

#[test]
fn include_and_exclude_keys_control_decryption() {
    let src = format!(
        "DOTENV_PUBLIC_KEY={PUBLIC}\nHELLO={ENCRYPTED_WORLD}\nHELLO2={ENCRYPTED_WORLD}\nOTHER={ENCRYPTED_WORLD}"
    );
    let result = parse(
        &src,
        &ParseOptions {
            ring: HashMap::from([(PUBLIC.to_owned(), PRIVATE.to_owned())]),
            include_keys: vec!["HELLO*".to_owned()],
            exclude_keys: vec!["HELLO2".to_owned()],
            ..Default::default()
        },
    );
    assert_eq!(result.parsed["HELLO"], "World");
    assert_eq!(result.parsed["HELLO2"], ENCRYPTED_WORLD);
    assert_eq!(result.parsed["OTHER"], ENCRYPTED_WORLD);
    assert!(result.errors.is_empty());
}

#[test]
fn array_mode_preserves_duplicate_values() {
    let result = parsearrays(
        "HELLO=one\nHELLO=two",
        &ParseOptions {
            ..Default::default()
        },
    );
    assert_eq!(
        result.parsed["HELLO"],
        vec!["one".to_owned(), "two".to_owned()]
    );
}
