use super::*;

/// Validates original strings and returns a redacted copy and ordered diagnostics.
/// Undeclared keys inherit redaction from the `"*"` policy entry.
///
/// ```
/// use dotenvx_primitives::{check, policy};
/// use std::collections::HashMap;
/// let rules = policy("redacted = true\n[env.TOKEN]", None)?;
/// let result = check(&rules, &HashMap::from([("TOKEN".into(), "secret".into())]));
/// assert_eq!(result.checked["TOKEN"], "[REDACTED]");
/// assert!(result.errors.is_empty());
/// # Ok::<(), dotenvx_primitives::Error>(())
/// ```
pub fn check(policy: &Policy, env: &HashMap<String, String>) -> CheckResult {
    validate(policy, env)
}

/// Checks every stored value for each key, preserving duplicate assignments.
pub fn storagecheck(
    policy: &StoragePolicy,
    scanned: &HashMap<String, Vec<String>>,
) -> StorageCheckResult {
    let mut keys: Vec<_> = policy
        .keys
        .keys()
        .filter(|key| key.as_str() != "*")
        .cloned()
        .collect();
    let mut extra: Vec<_> = scanned
        .keys()
        .filter(|key| !keys.contains(key))
        .cloned()
        .collect();
    extra.sort();
    keys.extend(extra);
    let mut errors = Vec::new();
    for key in keys {
        let Some(entry) = policy.keys.get(&key).or_else(|| policy.keys.get("*")) else {
            continue;
        };
        let selected = StoragePolicy {
            keys: IndexMap::from([(key.clone(), entry.clone())]),
        };
        let entries = scanned.get(&key).filter(|entries| !entries.is_empty());
        if let Some(entries) = entries {
            for value in entries {
                errors.extend(
                    validate(&selected, &HashMap::from([(key.clone(), value.clone())])).errors,
                );
            }
        } else {
            errors
                .extend(validate(&selected, &HashMap::from([(key.clone(), String::new())])).errors);
        }
    }
    StorageCheckResult {
        checked: scanned.clone(),
        errors,
    }
}

fn validate<K: PolicyEntry>(
    policy: &ResolvedPolicy<K>,
    env: &HashMap<String, String>,
) -> CheckResult {
    let plaintext = |key: &str| {
        policy
            .keys
            .get(key)
            .or_else(|| policy.keys.get("*"))
            .is_none_or(|entry| !entry.redacted())
    };
    let secrets: Vec<_> = env
        .iter()
        .filter(|(key, _)| !plaintext(key))
        .map(|(_, v)| v.as_str())
        .collect();
    let checked = env
        .iter()
        .map(|(key, value)| {
            (
                key.clone(),
                if !plaintext(key) && value.is_empty() {
                    "[REDACTED]".into()
                } else {
                    redact(value, &secrets)
                },
            )
        })
        .collect();
    let mut errors = Vec::new();
    let mut entries: Vec<_> = policy.keys.iter().filter(|(key, _)| *key != "*").collect();
    if let Some(defaults) = policy.keys.get("*") {
        let mut undeclared: Vec<_> = env
            .keys()
            .filter(|key| key.as_str() == "*" || !policy.keys.contains_key(*key))
            .collect();
        undeclared.sort();
        entries.extend(undeclared.into_iter().map(|key| (key, defaults)));
    }
    for (key, entry) in entries {
        let rules = entry.rules();
        let kind = rules.r#type;
        let mut add = |rule: &str, message: String| {
            errors.push(Diagnostic {
                key: key.clone(),
                code: entry.diagnostic_code().into(),
                rule: rule.into(),
                message: format!("{message} per Dotenv.toml"),
                strict: rules.strict,
            })
        };
        let value = env.get(key).map(String::as_str).unwrap_or("");
        if trim(value).is_empty() {
            if rules.required {
                add("required", format!("{key} is required"));
            }
            continue;
        }
        if !valid(kind, value) {
            let name = if kind.integer() {
                "integer"
            } else {
                kind.name()
            };
            add(kind.name(), format!("{key} must be a valid {name}"));
            continue;
        }
        if rules.r#enum.as_ref().is_some_and(|choices| {
            !choices.iter().any(|choice| {
                if kind.integer() {
                    integer(choice) == integer(value)
                } else {
                    choice == value
                }
            })
        }) {
            add("enum", format!("{key} is not an allowed value"));
        }
        if kind.integer() || kind == ValueType::String {
            let size = if kind.integer() {
                integer(value).unwrap()
            } else {
                BigInt::from(value.chars().count())
            };
            for (bound, below) in [(&rules.min, true), (&rules.max, false)] {
                if let Some(bound) = bound {
                    if let Some(n) = integer(bound) {
                        if (below && size < n) || (!below && size > n) {
                            add(
                                if kind == ValueType::Port {
                                    "port"
                                } else if below {
                                    "min"
                                } else {
                                    "max"
                                },
                                format!(
                                    "{key} must be at {} {bound}{}",
                                    if below { "least" } else { "most" },
                                    if kind.integer() {
                                        ""
                                    } else {
                                        " characters long"
                                    }
                                ),
                            );
                        }
                    }
                }
            }
        }
    }
    CheckResult { checked, errors }
}
