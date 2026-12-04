use dotenvx_primitives::{
    decrypt, derive, encrypt, encrypted, evaluate, expand, injectsummary, keypair, keyring, parse,
    parsearrays, publickeys, r#match, scan, sealed, upsert, EvaluateOptions, ExpandOptions,
    KeyringOptions, ParseOptions, ScanOptions,
};

#[test]
fn exports_every_dotenvx_primitive() {
    let _ = decrypt;
    let _ = derive;
    let _ = encrypt;
    let _ = encrypted;
    let _ = evaluate;
    let _ = expand;
    let _ = injectsummary;
    let _ = keypair;
    let _ = keyring;
    let _ = parse;
    let _ = parsearrays;
    let _ = publickeys;
    let _ = scan;
    let _ = sealed;
    let _ = upsert;

    let matcher = r#match(&["DOTENV_*"], &["DOTENV_PRIVATE_*"]);
    assert!(matcher("DOTENV_PUBLIC_KEY"));
    assert!(!matcher("DOTENV_PRIVATE_KEY"));

    let _ = EvaluateOptions::default();
    let _ = ExpandOptions::default();
    let _ = KeyringOptions::default();
    let _ = ParseOptions::default();
    let _ = ScanOptions::default();
}
