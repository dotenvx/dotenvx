use std::collections::HashMap;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use dotenvx_primitives::{keyring, KeyringOptions};

const PRIVATE_A: &str = "a4547dcd9d3429615a3649bb79e87edb62ee6a74b007075e9141ae44f5fb412c";
const PUBLIC_A: &str = "03da6adce70a0e5b1b518357e8b5ecc9d85e79284908b4a87ed0c9974bcae60fa4";
const PRIVATE_B: &str = "bc0abbb65ae0929b0b492035c57bd742527ad5cc0bb4f28155b62ac8c41324c8";
const PUBLIC_B: &str = "034f7d7ea8fd77b2d2141d86747b709b8e54c3eead6c8740947d0536ab8a5d910c";

#[test]
fn indexes_environment_private_keys_by_derived_public_key() {
    let ring = keyring(&KeyringOptions {
        process_env: HashMap::from([
            ("DOTENV_PRIVATE_KEY".to_owned(), PRIVATE_A.to_owned()),
            (
                "DOTENV_PRIVATE_KEY_PRODUCTION".to_owned(),
                PRIVATE_B.to_owned(),
            ),
            ("UNRELATED".to_owned(), "ignored".to_owned()),
        ]),
        ..Default::default()
    })
    .unwrap();

    assert_eq!(ring[PUBLIC_A], PRIVATE_A);
    assert_eq!(ring[PUBLIC_B], PRIVATE_B);
}

#[test]
fn indexes_public_keys_with_blank_private_values() {
    let ring = keyring(&KeyringOptions {
        process_env: HashMap::from([("DOTENV_PUBLIC_KEY".to_owned(), PUBLIC_A.to_owned())]),
        ..Default::default()
    })
    .unwrap();

    assert_eq!(ring[PUBLIC_A], "");
}

#[test]
fn reads_duplicate_and_comma_separated_keys_from_files() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("dotenvx-primitives-rs-{nonce}"));
    let path = dir.join(".env.keys");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        &path,
        format!("DOTENV_PRIVATE_KEY={PRIVATE_A}\nDOTENV_PRIVATE_KEY={PRIVATE_B},{PRIVATE_A}\n"),
    )
    .unwrap();

    let ring = keyring(&KeyringOptions {
        key_files: vec![path],
        ..Default::default()
    })
    .unwrap();

    assert_eq!(ring.len(), 2);
    assert_eq!(ring[PUBLIC_A], PRIVATE_A);
    assert_eq!(ring[PUBLIC_B], PRIVATE_B);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn fills_an_existing_public_key_entry_when_private_key_is_found() {
    let ring = keyring(&KeyringOptions {
        process_env: HashMap::from([("DOTENV_PRIVATE_KEY".to_owned(), PRIVATE_A.to_owned())]),
        ring: HashMap::from([(PUBLIC_A.to_owned(), String::new())]),
        ..Default::default()
    })
    .unwrap();

    assert_eq!(ring[PUBLIC_A], PRIVATE_A);
}

#[test]
fn ignores_invalid_private_keys() {
    let ring = keyring(&KeyringOptions {
        process_env: HashMap::from([(
            "DOTENV_PRIVATE_KEY".to_owned(),
            "invalid-private-key".to_owned(),
        )]),
        ..Default::default()
    })
    .unwrap();

    assert!(ring.is_empty());
}
