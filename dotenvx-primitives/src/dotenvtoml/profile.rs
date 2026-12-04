use super::*;

/// Selects files from explicit options and supplied environment values.
/// `ProfileOptions::default()` snapshots the current process environment.
///
/// ```
/// use dotenvx_primitives::{profile, ProfileOptions};
/// let files = profile(r#"profiles.development = [".env.local", ".env"]"#, &ProfileOptions::default())?;
/// assert_eq!(files, ".env.local,.env");
/// # Ok::<(), dotenvx_primitives::Error>(())
/// ```
pub fn profile(source: &str, options: &ProfileOptions) -> Result<String, Error> {
    let doc = prepare(source)?;
    if options.environment_keys.iter().any(String::is_empty) {
        return Err(malformed(
            "environment_keys must contain nonempty variable names",
        ));
    }
    let named = |name: &str| {
        doc.profiles
            .get(name)
            .cloned()
            .ok_or_else(|| malformed(format!("No profile declaration for name: {name}")))
    };
    let first = |keys: &[String]| {
        keys.iter()
            .filter_map(|key| options.process_env.get(key))
            .find(|value| !value.is_empty())
    };
    let files = if let Some(files) = &options.f {
        split(files)?
    } else if let Some(name) = &options.profile {
        named(name)?
    } else if let Some(files) = first(&[
        "DOTENV_FILE".into(),
        "DOTENV_PATH".into(),
        "DOTENV_F".into(),
    ]) {
        split(files)?
    } else if let Some(name) = first(&options.environment_keys) {
        named(name)?
    } else {
        doc.profiles
            .get("development")
            .cloned()
            .unwrap_or_else(|| vec![".env".into()])
    };
    let mut seen = HashSet::new();
    Ok(files
        .into_iter()
        .filter(|file| seen.insert(normalize(file)))
        .collect::<Vec<_>>()
        .join(","))
}
