use super::*;

/// Compiles Dotenv.toml text for a comma-separated file selection (`None` selects `.env`).
///
/// ```
/// use dotenvx_primitives::{policy, ValueType};
/// let rules = policy("[env.PORT]\ntype = \"port\"", None)?;
/// assert_eq!(rules.keys["PORT"].env.r#type, ValueType::Port);
/// # Ok::<(), dotenvx_primitives::Error>(())
/// ```
pub fn policy(source: &str, file: Option<&str>) -> Result<Policy, Error> {
    resolve(source, file, false, |item, name, strict| {
        item.compile(name, strict)
    })
}

/// Resolves storage requirements for exactly one file.
pub fn storagepolicy(source: &str, file: Option<&str>) -> Result<StoragePolicy, Error> {
    resolve(source, file, true, |item, _, strict| {
        Ok(item.compile_file(strict))
    })
}

fn resolve<K>(
    source: &str,
    file: Option<&str>,
    single: bool,
    compile: impl Fn(&Declaration, &str, bool) -> Result<K, Error>,
) -> Result<ResolvedPolicy<K>, Error> {
    let doc = prepare(source)?;
    let mut selected = Vec::new();
    let files = split(file.unwrap_or(".env"))?;
    if single && files.len() != 1 {
        return Err(malformed("File mode requires exactly one filename"));
    }
    for file in files {
        let key = normalize(&file);
        if !selected.contains(&key) {
            selected.push(key);
        }
    }
    let mut storage = doc.base.storage.unwrap_or_default();
    let mut merged = doc.base.items;
    let mut strict = doc.base.strict.unwrap_or(false);
    let mut required = doc.required;
    for key in selected.iter().rev() {
        if let Some(block) = doc.blocks.get(key) {
            if block.required.is_some() {
                required = block.required;
            }
            if let Some(rules) = &block.storage {
                storage.overlay(rules);
            }
            if let Some(value) = block.strict {
                strict = value;
            }
            for (name, item) in &block.items {
                merged.entry(name.clone()).or_default().overlay(item);
            }
        }
    }
    let defaults = Declaration {
        storage,
        required,
        redacted: doc.redacted,
        exec: doc.exec,
        expand: doc.expand,
        ..Declaration::default()
    };
    let mut keys = IndexMap::new();
    keys.insert("*".into(), compile(&defaults, "*", strict)?);
    for (name, item) in merged {
        let mut resolved = defaults.clone();
        resolved.overlay(&item);
        keys.insert(name.clone(), compile(&resolved, &name, strict)?);
    }
    Ok(ResolvedPolicy { keys })
}
