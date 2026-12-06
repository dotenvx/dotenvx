use std::collections::HashMap;

pub(super) fn environment_keys(process_env: &HashMap<String, String>) -> HashMap<String, String> {
    dotenvx_primitives::keyring(&dotenvx_primitives::KeyringOptions {
        process_env: process_env.clone(),
        key_files: vec![],
        ring: HashMap::new(),
    })
    .unwrap_or_default()
}

pub(super) fn has_environment_key(environment: &HashMap<String, String>, public: &str) -> bool {
    let core = dotenvx_primitives::public_key_metadata(public).0;
    environment
        .iter()
        .any(|(key, value)| dotenvx_primitives::public_keys_match(key, core) && !value.is_empty())
}

/// Summaries contain only public identifiers and custody labels, never key values.
pub fn metadata(
    filepath: String,
    source: &str,
    options: &dotenvx_primitives::ParseOptions,
    provided: &std::collections::HashMap<String, String>,
) -> crate::dotenvx_sdk::FileRecord {
    use dotenvx_primitives::{keyring, public_key_metadata, publickeys, KeyringOptions};
    let public_keys = publickeys(source);
    if public_keys.is_empty() || !needs_decryption(source, options) {
        return crate::dotenvx_sdk::FileRecord {
            filepath,
            public_keys,
            key_custodies: Vec::new(),
            parsed: None,
        };
    }
    let environment = environment_keys(&options.process_env);
    let files = keyring(&KeyringOptions {
        process_env: Default::default(),
        key_files: options.key_files.clone(),
        ..Default::default()
    })
    .unwrap_or_default();
    let mut key_custodies = Vec::new();
    for public in &public_keys {
        let (core, _) = public_key_metadata(public);
        let custody = if has_environment_key(&environment, public) {
            "environment"
        } else if files.iter().any(|(key, value)| {
            dotenvx_primitives::public_keys_match(key, core) && !value.is_empty()
        }) || provided
            .get(public)
            .is_some_and(|custody| matches!(custody.as_str(), ".env.keys" | "env-keys"))
        {
            "env-keys"
        } else {
            provided.get(public).map(String::as_str).unwrap_or("")
        };
        if !key_custodies.iter().any(|value| value == custody) {
            key_custodies.push(custody.to_owned());
        }
    }
    crate::dotenvx_sdk::FileRecord {
        filepath,
        public_keys,
        key_custodies,
        parsed: None,
    }
}

fn needs_decryption(source: &str, options: &dotenvx_primitives::ParseOptions) -> bool {
    use dotenvx_primitives::{encrypted, scan};

    scan(source, &Default::default())
        .parsed
        .iter()
        .any(|(name, values)| {
            if !options.overload {
                if let Some(existing) = options.process_env.get(name) {
                    return encrypted(existing);
                }
            }
            values.iter().any(|value| encrypted(value))
        })
}

pub fn resolve(
    source: &str,
    options: &mut dotenvx_primitives::ParseOptions,
    provider: &mut dyn FnMut(&str) -> Option<crate::dotenvx_sdk::CustodyKey<String>>,
) -> std::collections::HashMap<String, String> {
    use dotenvx_primitives::{derive, keyring, public_key_metadata, publickeys, KeyringOptions};

    let mut custodies = std::collections::HashMap::new();
    let public_keys = publickeys(source);
    if public_keys.is_empty() || !needs_decryption(source, options) {
        return custodies;
    }
    let environment = environment_keys(&options.process_env);
    let local = keyring(&KeyringOptions {
        process_env: options.process_env.clone(),
        key_files: options.key_files.clone(),
        ring: options.ring.clone(),
    })
    .unwrap_or_default();
    for public in public_keys {
        let (core, hint) = public_key_metadata(&public);
        if has_environment_key(&environment, &public)
            || local.iter().any(|(key, value)| {
                (key == &public
                    || (public_key_metadata(key).1.is_none()
                        && dotenvx_primitives::public_keys_match(key, core)))
                    && !value.is_empty()
            })
            || custodies.contains_key(&public)
        {
            continue;
        }
        if let Some(key) = provider(&public) {
            let matches_hint = hint.is_none_or(|hint| {
                hint == key.custody
                    || (hint == "1password" && key.custody == "onepassword")
                    || (is_keyring(hint) && is_keyring(&key.custody))
                    || (matches!(hint, "armored" | "enclaved") && key.custody == "armor")
            });
            if matches_hint
                && derive(&key.private_key)
                    .is_ok_and(|derived| dotenvx_primitives::public_keys_match(&derived, core))
            {
                options.ring.insert(public.clone(), key.private_key);
                custodies.insert(public, key.custody);
            }
        }
    }
    custodies
}

/// Resolve file references into the keyring without injecting their values.
pub(super) fn resolve_file<'a>(
    path: &std::path::Path,
    options: &'a crate::dotenvx_sdk::LoadOptions,
) -> impl Iterator<Item = Result<(String, String), crate::dotenvx_sdk::CustodyError<String>>> + 'a {
    let entries = std::fs::read_to_string(path)
        .ok()
        .map(|contents| dotenvx_primitives::scan(&contents, &Default::default()).parsed)
        .unwrap_or_default();

    entries
        .into_iter()
        .filter(|(name, _)| name.starts_with("DOTENV_PRIVATE_KEY"))
        .flat_map(|(name, values)| {
            values.into_iter().flat_map(move |value| {
                let name = name.clone();
                value
                    .split(',')
                    .map(|value| (name.clone(), value.to_owned()))
                    .collect::<Vec<_>>()
            })
        })
        .filter_map(move |(name, value)| {
            match crate::dotenvx_sdk::references::resolve(options, &name, &value) {
                Ok(Some(private)) => Some(
                    dotenvx_primitives::derive(&private)
                        .map(|public| (public, private))
                        .map_err(|_| crate::dotenvx_sdk::CustodyError {
                            code: "INVALID_PRIVATE_KEY".into(),
                            message: "secret reference did not resolve to a valid private key"
                                .into(),
                        }),
                ),
                Ok(None) => None,
                Err(error) => Some(Err(error)),
            }
        })
}

fn is_keyring(custody: &str) -> bool {
    matches!(
        custody,
        "keyring" | "native" | "macosKeychain" | "linuxSecretService" | "windowsCredentialManager"
    )
}
