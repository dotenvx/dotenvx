use dotenvx_primitives::{decrypt, derive, encrypt, encrypted, keypair};

const PRIVATE_A: &str = "a4547dcd9d3429615a3649bb79e87edb62ee6a74b007075e9141ae44f5fb412c";
const PUBLIC_A: &str = "03da6adce70a0e5b1b518357e8b5ecc9d85e79284908b4a87ed0c9974bcae60fa4";
const PRIVATE_B: &str = "bc0abbb65ae0929b0b492035c57bd742527ad5cc0bb4f28155b62ac8c41324c8";
const ENCRYPTED_WORLD: &str = "encrypted:BE9Y7LKANx77X1pv1HnEoil93fPa5c9rpL/1ps48uaRT9zM8VR6mHx9yM+HktKdsPGIZELuZ7rr2mn1gScsmWitppAgE/1lVprNYBCqiYeaTcKXjDUXU5LfsEsflnAsDhT/kWG1l";

#[test]
fn decrypts_known_javascript_ciphertext() {
    assert_eq!(decrypt(PRIVATE_A, ENCRYPTED_WORLD).unwrap(), "World");
    assert_eq!(decrypt(PRIVATE_A, "plain").unwrap(), "plain");
}

#[test]
fn encrypts_values_compatibly() {
    let first = encrypt(PUBLIC_A, "World").unwrap();
    let second = encrypt(PUBLIC_A, "World").unwrap();

    assert!(first.starts_with("encrypted:"));
    assert_ne!(first, second);
    assert_eq!(decrypt(PRIVATE_A, &first).unwrap(), "World");
    assert_eq!(decrypt(PRIVATE_A, &second).unwrap(), "World");
}

#[test]
fn creates_working_keypairs() {
    let generated = keypair(None).unwrap();
    let private_hex = generated
        .private_key
        .strip_prefix("DOTENV-PRIVATE-KEY-3-SECP256K1-")
        .unwrap();
    let public_hex = generated
        .public_key
        .strip_prefix("DOTENV-PUBLIC-KEY-3-SECP256K1-")
        .unwrap();
    assert_eq!(private_hex.len(), 64);
    assert_eq!(public_hex.len(), 66);
    assert!(private_hex
        .bytes()
        .chain(public_hex.bytes())
        .all(|byte| byte.is_ascii_hexdigit()));
    assert_eq!(
        derive(&generated.private_key).unwrap(),
        generated.public_key
    );

    let supplied = keypair(Some(PRIVATE_A)).unwrap();
    assert_eq!(supplied.private_key, PRIVATE_A);
    assert_eq!(supplied.public_key, PUBLIC_A);
}

#[test]
fn encrypts_and_derives_with_v3_keys() {
    let private = format!("DOTENV-PRIVATE-KEY-3-SECP256K1-{PRIVATE_A}");
    let public = format!("DOTENV-PUBLIC-KEY-3-SECP256K1-{PUBLIC_A}");
    let pair = keypair(Some(&private)).unwrap();
    assert_eq!(pair.private_key, private);
    assert_eq!(pair.public_key, public);

    let value = encrypt(&public, "World").unwrap();
    assert!(value.starts_with("DOTENV-CIPHERTEXT-3-SECP256K1-AES256GCM-03da6adce7-"));
    assert!(encrypted(&value));
    assert_eq!(decrypt(&private, &value).unwrap(), "World");
    assert_ne!(encrypt(&public, "World").unwrap(), value);
    assert_eq!(decrypt(PRIVATE_A, &value).unwrap(), "World");
    assert_eq!(decrypt(&private, ENCRYPTED_WORLD).unwrap(), "World");

    let known_payload = ENCRYPTED_WORLD.strip_prefix("encrypted:").unwrap();
    let known = format!("DOTENV-CIPHERTEXT-3-SECP256K1-AES256GCM-03da6adce7-{known_payload}");
    assert_eq!(decrypt(&private, &known).unwrap(), "World");
}

#[test]
fn rejects_invalid_v3_ciphertext_and_wrong_keys() {
    let private = format!("DOTENV-PRIVATE-KEY-3-SECP256K1-{PRIVATE_A}");
    let other_private = format!("DOTENV-PRIVATE-KEY-3-SECP256K1-{PRIVATE_B}");
    let public = derive(&private).unwrap();
    let value = encrypt(&public, "World").unwrap();

    assert_eq!(
        decrypt("", &value).unwrap_err().code(),
        "MISSING_PRIVATE_KEY"
    );
    assert_eq!(
        decrypt(&other_private, &value).unwrap_err().code(),
        "WRONG_PRIVATE_KEY"
    );
    let changed_kid = value.replacen("03da6adce7", "03da6adce8", 1);
    assert_eq!(
        decrypt(&private, &changed_kid).unwrap_err().code(),
        "WRONG_PRIVATE_KEY"
    );
    for invalid in [
        value.replacen("-3-", "-4-", 1),
        value.replacen("03da6adce7", "abc", 1),
        value.replacen("AES256GCM", "UNKNOWN", 1),
        "DOTENV-CIPHERTEXT-3-SECP256K1-AES256GCM-03da6adce7-!".to_owned(),
    ] {
        assert!(encrypted(&invalid));
        assert_eq!(
            decrypt(&private, &invalid).unwrap_err().code(),
            "DECRYPTION_FAILED"
        );
    }
}
