use super::*;

/// Returns the selected Dotenv.toml declarations with empty string values.
pub fn parsedotenvtoml(
    source: &str,
    file: Option<&str>,
) -> Result<IndexMap<String, String>, Error> {
    let mut keys = policy(source, file)?.keys;
    keys.shift_remove("*");
    Ok(keys.into_keys().map(|key| (key, String::new())).collect())
}
