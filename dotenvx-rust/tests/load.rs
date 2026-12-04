use std::{fs, process::Command, time::SystemTime};

#[test]
fn child_load() {
    let Ok(scenario) = std::env::var("DOTENVX_RUST_TEST") else {
        return;
    };
    if scenario == "missing" {
        assert!(dotenvx_official::load().is_err());
    } else {
        let values = dotenvx_official::load().unwrap();
        assert_eq!(values["HELLO"], "World");
        assert_eq!(values["EXISTING"], "process");
        assert!(std::env::var_os("HELLO").is_none());
    }
}

#[test]
fn public_api_loads_plaintext_and_encrypted_files_without_mutating_the_process() {
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory =
        std::env::temp_dir().join(format!("dotenvx-rust-{}-{nonce}", std::process::id()));
    fs::create_dir(&directory).unwrap();
    let pair = dotenvx_primitives::keypair(None).unwrap();
    let ciphertext = dotenvx_primitives::encrypt(&pair.public_key, "World").unwrap();
    for scenario in ["plaintext", "encrypted", "missing"] {
        let text = if scenario == "encrypted" {
            format!(
                "DOTENV_PUBLIC_KEY={}\nHELLO={ciphertext}\nEXISTING=file\n",
                pair.public_key
            )
        } else {
            "HELLO=World\nEXISTING=file\n".to_owned()
        };
        fs::write(directory.join(".env"), text).unwrap();
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "child_load", "--nocapture"])
            .current_dir(&directory)
            .env("DOTENVX_RUST_TEST", scenario)
            .env(
                "DOTENV_FILE",
                if scenario == "missing" {
                    "missing.env"
                } else {
                    ".env"
                },
            )
            .env("DOTENV_PRIVATE_KEY", &pair.private_key)
            .env("EXISTING", "process")
            .env("DOTENV_QUIET", "true")
            .env_remove("HELLO")
            .env_remove("DOTENV_CONVENTION")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fs::remove_dir_all(directory).unwrap();
}
