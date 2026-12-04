use dotenvx_primitives::{
    derive, encrypt, keyring, parse, parsearrays, KeyringOptions, ParseOptions,
};
use std::collections::HashMap;
use std::process::Command;

#[test]
fn defaults_read_process_environment() {
    const PRIVATE: &str = "a4547dcd9d3429615a3649bb79e87edb62ee6a74b007075e9141ae44f5fb412c";
    const MARKER: &str = "DOTENVX_DEFAULT_ENV_TEST_CHILD";
    if std::env::var_os(MARKER).is_none() {
        let dir = std::env::temp_dir().join(format!("dotenvx-default-env-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--exact",
                "defaults_read_process_environment",
                "--nocapture",
            ])
            .env_clear()
            .env(MARKER, "1")
            .env("DOTENV_PRIVATE_KEY", PRIVATE)
            .env("EXISTING", "environment")
            .env("HOST", "example.com")
            .current_dir(&dir);
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            command.env("INVALID_UNICODE", std::ffi::OsString::from_vec(vec![0xff]));
        }
        let output = command.output().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }

    assert!(!std::path::Path::new(".env.keys").exists());
    let public = derive(PRIVATE).unwrap();
    let src = format!(
        "DOTENV_PUBLIC_KEY={public}\nSECRET={}\nEXISTING=file\nURL=https://$HOST\n",
        encrypt(&public, "World").unwrap()
    );
    let options = ParseOptions::default();
    assert_eq!(
        keyring(&KeyringOptions::default()).unwrap()[&public],
        PRIVATE
    );
    let result = parse(&src, &options);
    assert!(result.errors.is_empty());
    assert_eq!(result.parsed["SECRET"], "World");
    assert_eq!(result.existed["EXISTING"], "environment");
    assert_eq!(result.parsed["URL"], "https://example.com");
    let arrays = parsearrays(&src, &options);
    assert!(arrays.errors.is_empty());
    assert_eq!(arrays.parsed["SECRET"], vec!["World"]);
    let overloaded = parse(
        &src,
        &ParseOptions {
            overload: true,
            ..options
        },
    );
    assert_eq!(overloaded.parsed["EXISTING"], "file");
    let isolated = parse(
        &src,
        &ParseOptions {
            process_env: HashMap::new(),
            ..Default::default()
        },
    );
    assert_eq!(isolated.errors[0].code(), "DECRYPTION_FAILED");
    assert_eq!(isolated.parsed["EXISTING"], "file");
    assert_eq!(isolated.parsed["URL"], "https://");
    assert!(keyring(&KeyringOptions {
        process_env: HashMap::new(),
        ..Default::default()
    })
    .unwrap()
    .is_empty());
}
