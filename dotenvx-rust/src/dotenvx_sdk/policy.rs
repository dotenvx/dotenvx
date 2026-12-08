use dotenvx_primitives::{check, policy, Diagnostic};
use std::collections::{HashMap, HashSet};
use std::{fs, io};

pub struct Settings {
    pub strict: bool,
    /// Root `exec`/`expand`, and the resolved value for each key declared under [env].
    pub exec: bool,
    pub exec_keys: HashMap<String, bool>,
    pub expand: bool,
    pub expand_keys: HashMap<String, bool>,
    source: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            strict: false,
            exec: false,
            exec_keys: HashMap::new(),
            expand: true,
            expand_keys: HashMap::new(),
            source: None,
        }
    }
}

/// Read only the current directory. Empty file selection resolves root defaults,
/// for early loading failures. File blocks are resolved later for validation.
pub fn read(cwd: &std::path::Path) -> Result<Settings, String> {
    let Some(source) = read_config(cwd).map_err(|error| error.to_string())? else {
        return Ok(Settings::default());
    };
    let resolved = policy(&source, Some(""))
        .map_err(|error| crate::dotenvx_sdk::format_error(error.code(), &error.to_string()))?;
    let root = resolved.keys.get("*");
    Ok(Settings {
        strict: root.is_some_and(|rule| rule.env.strict),
        exec: root.is_some_and(|rule| rule.exec),
        exec_keys: resolved
            .keys
            .iter()
            .filter(|(key, _)| key.as_str() != "*")
            .map(|(key, rule)| (key.clone(), rule.exec))
            .collect(),
        expand: root.is_none_or(|rule| rule.expand),
        expand_keys: resolved
            .keys
            .iter()
            .filter(|(key, _)| key.as_str() != "*")
            .map(|(key, rule)| (key.clone(), rule.expand))
            .collect(),
        source: Some(source),
    })
}

impl Settings {
    /// Validate declared keys and keys from loaded sources, using their final values.
    /// Unrelated inherited variables are outside the application's env-file policy.
    pub fn evaluate(
        &self,
        environment: &HashMap<String, String>,
        loaded_keys: &HashSet<String>,
        files: &[String],
    ) -> Result<Evaluation, String> {
        let Some(source) = &self.source else {
            return Ok(Evaluation::default());
        };
        let policy = policy(source, Some(&files.join(",")))
            .map_err(|error| crate::dotenvx_sdk::format_error(error.code(), &error.to_string()))?;
        let values = environment
            .iter()
            .filter(|(key, _)| loaded_keys.contains(*key) || policy.keys.contains_key(*key))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let result = check(&policy, &values);
        let mut secrets: Vec<String> = values
            .iter()
            .filter_map(|(key, value)| {
                // Public keys are identifiers, and stay visible just as in the Node CLI.
                if key == "DOTENV_PUBLIC_KEY" || key.starts_with("DOTENV_PUBLIC_KEY_") {
                    return None;
                }
                let rule = policy.keys.get(key).or_else(|| policy.keys.get("*"));
                (rule.is_some_and(|rule| rule.stdout.redacted) && !value.is_empty())
                    .then(|| value.clone())
            })
            .collect();
        secrets.sort();
        secrets.dedup();
        Ok(Evaluation {
            diagnostics: result.errors,
            secrets,
        })
    }
}

#[derive(Default)]
pub struct Evaluation {
    pub diagnostics: Vec<Diagnostic>,
    pub secrets: Vec<String>,
}

/// Supported policy names in lookup order.
pub const CONFIG_FILENAMES: [&str; 2] = ["Dotenv.toml", "dotenv.toml"];

/// Load the project policy from its working directory.
pub fn read_config(cwd: &std::path::Path) -> io::Result<Option<String>> {
    for filename in CONFIG_FILENAMES {
        match fs::read_to_string(cwd.join(filename)) {
            Ok(source) => return Ok(Some(source)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(io::Error::new(
                    error.kind(),
                    format!("could not read {filename}: {error}"),
                ));
            }
        }
    }
    Ok(None)
}
