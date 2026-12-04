use dotenvx_primitives::sealed;

#[test]
fn permits_blanks_references_and_existing_exemptions() {
    for src in [
        "",
        "KEY=",
        "KEY=\" \t\"",
        "KEY=encrypted:abc",
        "KEY=op://vault/item/password",
        "KEY=\"bw://My Account/password\"",
        "DOTENV_PUBLIC_KEY=public",
        "KEY_PLAIN=value",
        "KEY=op://vault/item/password\nOTHER=bw://item/username\nEMPTY=",
    ] {
        assert!(sealed(src, None), "{src}");
    }
}

#[test]
fn rejects_plaintext_and_unsupported_prefixes() {
    for value in [
        "plaintext",
        r"op\://vault/item/password",
        "OP://vault/item/password",
        "BW://item/password",
        "https://example.com",
        "prefix-op://vault/item/password",
        "$(some-command)",
        "${OTHER}",
    ] {
        assert!(!sealed(&format!("KEY={value}"), None), "{value}");
    }
}

#[test]
fn checks_every_duplicate_assignment() {
    for value in ["", "op://vault/item/password", "bw://item/password"] {
        assert!(!sealed(&format!("KEY=plaintext\nKEY={value}"), None));
        assert!(!sealed(&format!("KEY={value}\nKEY=plaintext"), None));
        assert!(!sealed(&format!("KEY={value}\nOTHER=plaintext"), None));
    }
}
