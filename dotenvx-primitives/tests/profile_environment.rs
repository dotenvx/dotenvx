use dotenvx_primitives::{profile, ProfileOptions};
use std::process::Command;

#[test]
fn profile_defaults_to_process_environment() {
    let source = "profiles.\"development\" = [\".env.local\", \".env\"]\nprofiles.\"production\" = [\".env.production\"]";
    if let Ok(expected) = std::env::var("DOTENVX_TEST_PROFILE_EXPECTED") {
        let mut options = ProfileOptions::default();
        assert_eq!(profile(source, &options).unwrap(), expected);
        options.process_env.clear();
        assert_eq!(profile(source, &options).unwrap(), ".env.local,.env");
        options
            .process_env
            .insert("NODE_ENV".into(), "production".into());
        assert_eq!(profile(source, &options).unwrap(), ".env.production");
        options.f = Some(".env.explicit".into());
        assert_eq!(profile(source, &options).unwrap(), ".env.explicit");
        return;
    }
    for (key, value, expected) in [
        ("NODE_ENV", "production", ".env.production"),
        ("DOTENV_F", ".env.custom", ".env.custom"),
    ] {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args([
            "--exact",
            "profile_defaults_to_process_environment",
            "--nocapture",
        ]);
        for name in [
            "DOTENV_FILE",
            "DOTENV_PATH",
            "DOTENV_F",
            "DOTENV_ENV",
            "APP_ENV",
            "RAILS_ENV",
            "RACK_ENV",
            "MIX_ENV",
            "NODE_ENV",
        ] {
            command.env_remove(name);
        }
        let result = command
            .env(key, value)
            .env("DOTENVX_TEST_PROFILE_EXPECTED", expected)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}
