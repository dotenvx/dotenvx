use std::{collections::HashMap, env, io};

/// Loads dotenv values for the current directory into a map.
pub fn load() -> io::Result<HashMap<String, String>> {
    let options = dotenvx_sdk::LoadOptions {
        cwd: env::current_dir()?,
        process_env: env::vars_os()
            .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
            .collect(),
        strict: true,
        ..Default::default()
    };
    let loaded = dotenvx_sdk::load(&options);
    if let Some(error) = loaded
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.strict)
    {
        return Err(io::Error::other(error.message.clone()));
    }
    if !options.quiet() {
        eprintln!("{}", loaded.inject_summary());
    }
    Ok(loaded.environment)
}

#[allow(dead_code, unused_imports)]
mod dotenvx_sdk;
