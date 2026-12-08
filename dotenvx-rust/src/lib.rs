use std::{collections::HashMap, env, io};

/// Options for [`load_with`]. The default matches [`load`].
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Return an error on any loading problem, instead of printing it and continuing.
    pub strict: bool,
    /// Run `$(...)` command substitution. `None` defers to `DOTENV_EXEC`, then Dotenv.toml (off).
    pub exec: Option<bool>,
    /// Expand `${VAR}` references. `None` defers to `DOTENV_EXPAND`, then Dotenv.toml (on).
    pub expand: Option<bool>,
}

/// Loads dotenv values for the current directory into a map.
pub fn load() -> io::Result<HashMap<String, String>> {
    load_with(Options::default())
}

/// Loads dotenv values with [`Options`]. Problems are printed to stderr, and only
/// become errors with `strict` (or `strict = true` in Dotenv.toml).
pub fn load_with(options: Options) -> io::Result<HashMap<String, String>> {
    let load_options = dotenvx_sdk::LoadOptions {
        cwd: env::current_dir()?,
        process_env: env::vars_os()
            .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
            .collect(),
        strict: options.strict,
        exec: options.exec,
        expand: options.expand,
        ..Default::default()
    };
    let loaded = dotenvx_sdk::load(&load_options);
    if let Some(error) = loaded
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.strict)
    {
        return Err(io::Error::other(error.message.clone()));
    }
    for diagnostic in &loaded.diagnostics {
        let mark = if diagnostic.code == "EXEC_DISABLED" {
            "⚠"
        } else {
            "☠"
        };
        eprintln!("{mark} {}", diagnostic.message);
    }
    if !load_options.quiet() {
        eprintln!("{}", loaded.inject_summary());
    }
    Ok(loaded.environment)
}

#[allow(dead_code, unused_imports)]
mod dotenvx_sdk;
