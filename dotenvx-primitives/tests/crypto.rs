use dotenvx_primitives::{decrypt, derive, encrypt, encrypted, keypair, publickeys, sealed};

const PRIVATE_A: &str = "a4547dcd9d3429615a3649bb79e87edb62ee6a74b007075e9141ae44f5fb412c";
const PUBLIC_A: &str = "03da6adce70a0e5b1b518357e8b5ecc9d85e79284908b4a87ed0c9974bcae60fa4";
const PRIVATE_B: &str = "bc0abbb65ae0929b0b492035c57bd742527ad5cc0bb4f28155b62ac8c41324c8";
const PUBLIC_B: &str = "034f7d7ea8fd77b2d2141d86747b709b8e54c3eead6c8740947d0536ab8a5d910c";
const ENCRYPTED_WORLD: &str = "encrypted:BE9Y7LKANx77X1pv1HnEoil93fPa5c9rpL/1ps48uaRT9zM8VR6mHx9yM+HktKdsPGIZELuZ7rr2mn1gScsmWitppAgE/1lVprNYBCqiYeaTcKXjDUXU5LfsEsflnAsDhT/kWG1l";

#[test]
fn derives_compressed_secp256k1_public_keys() {
    assert_eq!(derive(PRIVATE_A).unwrap(), PUBLIC_A);
    assert_eq!(derive(PRIVATE_B).unwrap(), PUBLIC_B);
    assert!(derive("").is_err());
    assert!(derive("invalid-private-key").is_err());
}

#[test]
fn decrypts_known_javascript_ciphertext() {
    assert_eq!(decrypt(PRIVATE_A, ENCRYPTED_WORLD).unwrap(), "World");
    assert_eq!(decrypt(PRIVATE_A, "plain").unwrap(), "plain");
}

#[test]
fn reports_compatible_decryption_error_codes() {
    assert_eq!(
        decrypt("", ENCRYPTED_WORLD).unwrap_err().code(),
        "MISSING_PRIVATE_KEY"
    );
    assert_eq!(
        decrypt("invalid-private-key", ENCRYPTED_WORLD)
            .unwrap_err()
            .code(),
        "INVALID_PRIVATE_KEY"
    );
    assert_eq!(
        decrypt(
            "9c1ab41477004e68066129a8866887d316ba5d7177593dbc5e3026d6f64d32f8",
            ENCRYPTED_WORLD,
        )
        .unwrap_err()
        .code(),
        "WRONG_PRIVATE_KEY"
    );
    assert_eq!(
        decrypt(PRIVATE_A, "encrypted:not-base64")
            .unwrap_err()
            .code(),
        "DECRYPTION_FAILED"
    );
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
fn identifies_encrypted_values() {
    assert!(encrypted("encrypted:abc123"));
    assert!(encrypted("encrypted:"));
    assert!(!encrypted("ENCRYPTED:abc123"));
    assert!(!encrypted("abc123"));
}

#[test]
fn extracts_public_key_metadata() {
    let src = format!("DOTENV_PUBLIC_KEY={PUBLIC_A}\nDOTENV_PUBLIC_KEY_PRODUCTION={PUBLIC_B}");
    assert_eq!(publickeys(&src), vec![PUBLIC_A, PUBLIC_B]);

    let duplicates = format!("DOTENV_PUBLIC_KEY={PUBLIC_A}\nDOTENV_PUBLIC_KEY={PUBLIC_B}");
    assert_eq!(publickeys(&duplicates), vec![PUBLIC_B]);
}

#[test]
fn determines_whether_a_source_is_sealed() {
    assert!(sealed("", None));
    assert!(sealed("HELLO=encrypted:1234", None));
    assert!(sealed(
        "DOTENV_PUBLIC_KEY=somevalue\nHELLO=encrypted:1234",
        None
    ));
    assert!(!sealed("HELLO=World", None));
    assert!(!sealed("HELLO=encrypted:1234\nHELLO=World", None));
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

#[test]
fn compares_full_public_key_identities_across_encodings() {
    use dotenvx_primitives::public_keys_match;
    let public = format!("DOTENV-PUBLIC-KEY-3-SECP256K1-{PUBLIC_A}?custody=armor");
    assert!(public_keys_match(PUBLIC_A, &public));
    assert!(public_keys_match(&public, &PUBLIC_A.to_uppercase()));
    assert!(!public_keys_match(PUBLIC_B, &public));
    assert!(!public_keys_match(
        &format!("DOTENV-PUBLIC-KEY-4-SECP256K1-{PUBLIC_A}"),
        &public
    ));
    assert!(!public_keys_match("invalid", "invalid"));
}

#[test]
fn migrates_envelopes_without_a_private_key_or_changing_the_payload() {
    use dotenvx_primitives::{ciphertext_to_v3, public_key_to_v3};
    let public = public_key_to_v3(PUBLIC_A).unwrap();
    assert_eq!(public, format!("DOTENV-PUBLIC-KEY-3-SECP256K1-{PUBLIC_A}"));
    let hinted = format!("{public}?custody=armor&other=keep");
    assert_eq!(public_key_to_v3(&hinted).unwrap(), hinted);
    let migrated = ciphertext_to_v3(&public, ENCRYPTED_WORLD).unwrap();
    assert_eq!(
        migrated,
        format!(
            "DOTENV-CIPHERTEXT-3-SECP256K1-AES256GCM-{}-{}",
            &PUBLIC_A[..10],
            ENCRYPTED_WORLD.strip_prefix("encrypted:").unwrap()
        )
    );
    assert_eq!(decrypt(PRIVATE_A, &migrated).unwrap(), "World");
    assert_eq!(ciphertext_to_v3(&hinted, &migrated).unwrap(), migrated);
    assert!(ciphertext_to_v3(PUBLIC_B, &migrated).is_err());
    assert!(public_key_to_v3("invalid").is_err());
    for value in [
        "encrypted:",
        "encrypted:not-base64",
        "encrypted:YWJj",
        "DOTENV-CIPHERTEXT-4-unknown",
    ] {
        assert!(ciphertext_to_v3(PUBLIC_A, value).is_err());
    }
}

#[test]
fn restores_classic_envelopes_without_changing_key_identity_or_payload() {
    use dotenvx_primitives::{
        ciphertext_to_classic, ciphertext_to_v3, public_key_to_classic, public_key_to_v3,
    };
    let public = format!("{}?custody=armor", public_key_to_v3(PUBLIC_A).unwrap());
    let migrated = ciphertext_to_v3(&public, ENCRYPTED_WORLD).unwrap();
    assert_eq!(public_key_to_classic(&public).unwrap(), PUBLIC_A);
    assert_eq!(
        ciphertext_to_classic(&public, &migrated).unwrap(),
        ENCRYPTED_WORLD
    );
    assert_eq!(
        ciphertext_to_classic(PUBLIC_A, ENCRYPTED_WORLD).unwrap(),
        ENCRYPTED_WORLD
    );
    assert!(ciphertext_to_classic(PUBLIC_B, &migrated).is_err());
    assert!(ciphertext_to_classic(PUBLIC_A, "encrypted:invalid").is_err());
}
