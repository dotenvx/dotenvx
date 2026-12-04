use std::collections::HashMap;

use dotenvx_primitives::{parse, parsearrays, ParseOptions};

const PRIVATE_A: &str = "a4547dcd9d3429615a3649bb79e87edb62ee6a74b007075e9141ae44f5fb412c";
const PUBLIC_A: &str = "03da6adce70a0e5b1b518357e8b5ecc9d85e79284908b4a87ed0c9974bcae60fa4";
const PRIVATE_B: &str = "bc0abbb65ae0929b0b492035c57bd742527ad5cc0bb4f28155b62ac8c41324c8";
const PUBLIC_B: &str = "034f7d7ea8fd77b2d2141d86747b709b8e54c3eead6c8740947d0536ab8a5d910c";
const ENCRYPTED_WORLD: &str = "encrypted:BE9Y7LKANx77X1pv1HnEoil93fPa5c9rpL/1ps48uaRT9zM8VR6mHx9yM+HktKdsPGIZELuZ7rr2mn1gScsmWitppAgE/1lVprNYBCqiYeaTcKXjDUXU5LfsEsflnAsDhT/kWG1l";

#[test]
fn parse_evaluates_command_substitutions() {
    let result = parse(
        "HELLO=$(printf World)\nTRIMMED=$(printf 'value\\n')",
        &Default::default(),
    );

    assert_eq!(result.parsed["HELLO"], "World");
    assert_eq!(result.parsed["TRIMMED"], "value");
}

#[test]
fn parse_respects_quote_semantics() {
    let result = parse(
        "A=World\nDOUBLE=\"$A\\nMoon\"\nSINGLE='$A\\nMoon'\nESCAPED=\\$A",
        &Default::default(),
    );

    assert_eq!(result.parsed["DOUBLE"], "World\nMoon");
    assert_eq!(result.parsed["SINGLE"], "$A\\nMoon");
    assert_eq!(result.parsed["ESCAPED"], "$A");
}

#[test]
fn parse_tries_every_private_key_before_reporting_failure() {
    let src = format!("DOTENV_PUBLIC_KEY={PUBLIC_A}\nHELLO={ENCRYPTED_WORLD}");
    let result = parse(
        &src,
        &ParseOptions {
            ring: HashMap::from([
                (PUBLIC_B.to_owned(), PRIVATE_B.to_owned()),
                (PUBLIC_A.to_owned(), PRIVATE_A.to_owned()),
            ]),
            ..Default::default()
        },
    );

    assert_eq!(result.parsed["HELLO"], "World");
    assert!(result.errors.is_empty());
}

#[test]
fn parse_does_not_report_intentionally_excluded_ciphertext() {
    let src = format!("DOTENV_PUBLIC_KEY={PUBLIC_A}\nHELLO={ENCRYPTED_WORLD}");
    let result = parse(
        &src,
        &ParseOptions {
            ring: HashMap::from([(PUBLIC_A.to_owned(), PRIVATE_A.to_owned())]),
            exclude_keys: vec!["HELLO".to_owned()],
            ..Default::default()
        },
    );

    assert_eq!(result.parsed["HELLO"], ENCRYPTED_WORLD);
    assert!(result.errors.is_empty());
}

#[test]
fn parse_classifies_preexisting_plaintext_and_decrypted_ciphertext() {
    let src = format!("DOTENV_PUBLIC_KEY={PUBLIC_A}\nHELLO={ENCRYPTED_WORLD}");
    let plaintext = parse(
        &src,
        &ParseOptions {
            process_env: HashMap::from([
                ("DOTENV_PUBLIC_KEY".to_owned(), PUBLIC_A.to_owned()),
                ("HELLO".to_owned(), "machine".to_owned()),
            ]),
            ring: HashMap::from([(PUBLIC_A.to_owned(), PRIVATE_A.to_owned())]),
            ..Default::default()
        },
    );
    assert_eq!(plaintext.existed["HELLO"], "machine");
    assert!(!plaintext.injected.contains_key("HELLO"));

    let ciphertext = parse(
        &src,
        &ParseOptions {
            process_env: HashMap::from([
                ("DOTENV_PUBLIC_KEY".to_owned(), PUBLIC_A.to_owned()),
                ("HELLO".to_owned(), ENCRYPTED_WORLD.to_owned()),
            ]),
            ring: HashMap::from([(PUBLIC_A.to_owned(), PRIVATE_A.to_owned())]),
            ..Default::default()
        },
    );
    assert_eq!(ciphertext.injected["HELLO"], "World");
    assert!(!ciphertext.existed.contains_key("HELLO"));
}

#[test]
fn parse_array_mode_classifies_duplicate_existing_values() {
    let result = parsearrays(
        "HELLO=one\nHELLO=two",
        &ParseOptions {
            process_env: HashMap::from([("HELLO".to_owned(), "machine".to_owned())]),
            ..Default::default()
        },
    );

    assert_eq!(
        result.parsed["HELLO"],
        vec!["machine".to_owned(), "machine".to_owned()]
    );
    assert_eq!(
        result.existed["HELLO"],
        vec!["machine".to_owned(), "machine".to_owned()]
    );
}
