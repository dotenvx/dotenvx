mod check;
mod parsedotenvtoml;
mod policy;
pub use parsedotenvtoml::parsedotenvtoml;
mod profile;
pub use check::{check, storagecheck};
pub use policy::{policy, storagepolicy};
pub use profile::profile;

/// Root `telemetry` setting from Dotenv.toml text. `Some(false)` opts the
/// project out of anonymous CLI telemetry. Malformed input returns `MALFORMED_DOTENV_TOML`.
pub fn telemetry(source: &str) -> Result<Option<bool>, Error> {
    Ok(parser::parse(source)?.telemetry)
}
mod parser;
use crate::{redact, Error};
use indexmap::IndexMap;
use num_bigint::BigInt;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ValueType {
    #[default]
    String,
    Integer,
    Boolean,
    Port,
    Url,
    Email,
    Ip,
    Any,
    Encrypted,
    Plaintext,
}
impl ValueType {
    fn name(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Integer => "integer",
            Self::Boolean => "boolean",
            Self::Port => "port",
            Self::Url => "url",
            Self::Email => "email",
            Self::Ip => "ip",
            Self::Any => "any",
            Self::Encrypted => "encrypted",
            Self::Plaintext => "plaintext",
        }
    }
    fn integer(self) -> bool {
        matches!(self, Self::Integer | Self::Port)
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ValueRules {
    pub r#type: ValueType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#enum: Option<Vec<String>>,
    pub required: bool,
    pub strict: bool,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct StdoutPolicy {
    pub redacted: bool,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct KeyPolicy {
    pub env: ValueRules,
    pub stdout: StdoutPolicy,
    /// Whether `$(...)` command substitution runs for this key.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub exec: bool,
    /// Whether `${VAR}` and `$VAR` expand for this key.
    #[serde(skip_serializing_if = "Clone::clone")]
    pub expand: bool,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ResolvedPolicy<K> {
    pub keys: IndexMap<String, K>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct StorageKeyPolicy {
    pub storage: ValueRules,
}
impl<K> Default for ResolvedPolicy<K> {
    fn default() -> Self {
        Self {
            keys: IndexMap::new(),
        }
    }
}

pub type Policy = ResolvedPolicy<KeyPolicy>;
pub type StoragePolicy = ResolvedPolicy<StorageKeyPolicy>;

pub trait PolicyEntry {
    fn diagnostic_code(&self) -> &'static str {
        "INVALID_ENV"
    }
    fn rules(&self) -> &ValueRules;
    fn redacted(&self) -> bool {
        false
    }
}
impl PolicyEntry for KeyPolicy {
    fn rules(&self) -> &ValueRules {
        &self.env
    }
    fn redacted(&self) -> bool {
        self.stdout.redacted
    }
}
impl PolicyEntry for StorageKeyPolicy {
    fn diagnostic_code(&self) -> &'static str {
        "INVALID_STORAGE"
    }
    fn rules(&self) -> &ValueRules {
        &self.storage
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Diagnostic {
    pub key: String,
    pub code: String,
    pub rule: String,
    pub message: String,
    pub strict: bool,
}
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CheckResult {
    pub checked: HashMap<String, String>,
    pub errors: Vec<Diagnostic>,
}
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StorageCheckResult {
    pub checked: HashMap<String, Vec<String>>,
    pub errors: Vec<Diagnostic>,
}
#[derive(Clone, Debug)]
pub struct ProfileOptions {
    pub profile: Option<String>,
    pub f: Option<String>,
    pub process_env: HashMap<String, String>,
    pub environment_keys: Vec<String>,
}
impl Default for ProfileOptions {
    fn default() -> Self {
        Self {
            profile: None,
            f: None,
            process_env: crate::current_process_env(),
            environment_keys: [
                "DOTENV_ENV",
                "APP_ENV",
                "RAILS_ENV",
                "RACK_ENV",
                "MIX_ENV",
                "NODE_ENV",
            ]
            .map(str::to_owned)
            .to_vec(),
        }
    }
}
#[derive(Clone, Debug, Default)]
struct StorageRules {
    kind: Option<ValueType>,
    required: Option<bool>,
    strict: Option<bool>,
}
impl StorageRules {
    fn overlay(&mut self, other: &Self) {
        if other.kind.is_some() {
            self.kind = other.kind;
        }
        if other.required.is_some() {
            self.required = other.required;
        }
        if other.strict.is_some() {
            self.strict = other.strict;
        }
    }
}
#[derive(Clone, Debug, Default)]
struct Declaration {
    strict: Option<bool>,
    storage: StorageRules,
    r#type: Option<ValueType>,
    min: Option<String>,
    max: Option<String>,
    r#enum: Option<Vec<String>>,
    required: Option<bool>,
    redacted: Option<bool>,
    exec: Option<bool>,
    expand: Option<bool>,
}
impl Declaration {
    fn overlay(&mut self, other: &Self) {
        macro_rules! field { ($($f:ident),*) => { $(if other.$f.is_some() { self.$f = other.$f.clone(); })* }; }
        field!(strict, r#type, min, max, r#enum, required, redacted, exec, expand);
        self.storage.overlay(&other.storage);
    }
    fn compile_file(&self, strict: bool) -> StorageKeyPolicy {
        StorageKeyPolicy {
            storage: ValueRules {
                r#type: self.storage.kind.unwrap_or(ValueType::Any),
                min: None,
                max: None,
                r#enum: None,
                required: self.required.unwrap_or(false),
                strict: self.strict.unwrap_or(strict),
            },
        }
    }
    fn compile(&self, name: &str, strict: bool) -> Result<KeyPolicy, Error> {
        let kind = self.r#type.unwrap_or_default();
        let mut min = self.min.as_deref().and_then(integer);
        let mut max = self.max.as_deref().and_then(integer);
        if min.is_some() || max.is_some() {
            if !kind.integer() && kind != ValueType::String {
                return Err(malformed(format!("Invalid Dotenv.toml range for {name}: min and max require string, integer, or port")));
            }
            if kind == ValueType::String
                && [&min, &max]
                    .into_iter()
                    .flatten()
                    .any(|n| n < &BigInt::from(0))
            {
                return Err(malformed(format!(
                    "Invalid Dotenv.toml length for {name}: bounds must be nonnegative"
                )));
            }
        }
        if kind == ValueType::Port {
            min = Some(min.unwrap_or_default().max(BigInt::from(0)));
            max = Some(
                max.unwrap_or_else(|| BigInt::from(65535))
                    .min(BigInt::from(65535)),
            );
        }
        if matches!((&min, &max), (Some(a), Some(b)) if a > b) {
            return Err(malformed(format!(
                "Invalid Dotenv.toml range for {name}: min must be less than or equal to max"
            )));
        }
        if self.r#enum.as_ref().is_some_and(|choices| {
            choices.iter().any(|v| {
                !valid(kind, v)
                    || (kind == ValueType::Port
                        && !integer(v)
                            .is_some_and(|n| n >= BigInt::from(0) && n <= BigInt::from(65535)))
            })
        }) {
            return Err(malformed(format!(
                "Invalid Dotenv.toml enum for {name}: expected {} choices",
                kind.name()
            )));
        }
        Ok(KeyPolicy {
            env: ValueRules {
                r#type: kind,
                min: min.map(|n| n.to_string()),
                max: max.map(|n| n.to_string()),
                r#enum: self.r#enum.clone(),
                required: self.required.unwrap_or(false),
                strict: self.strict.unwrap_or(strict),
            },
            stdout: StdoutPolicy {
                redacted: self.redacted.unwrap_or(false),
            },
            exec: self.exec.unwrap_or(false),
            expand: self.expand.unwrap_or(true),
        })
    }
}
#[derive(Default)]
struct Block {
    required: Option<bool>,
    storage: Option<StorageRules>,
    strict: Option<bool>,
    items: IndexMap<String, Declaration>,
}
#[derive(Default)]
struct Document {
    required: Option<bool>,
    redacted: Option<bool>,
    exec: Option<bool>,
    expand: Option<bool>,
    telemetry: Option<bool>,
    base: Block,
    blocks: IndexMap<String, Block>,
    profiles: IndexMap<String, Vec<String>>,
}
fn malformed(message: impl Into<String>) -> Error {
    Error::new("MALFORMED_DOTENV_TOML", message)
}
fn filename(value: &str) -> Result<String, Error> {
    if trim(value).is_empty()
        || value.contains(['\0', '\r', '\n', ',', '*', '?', '[', ']'])
        || value.contains("${")
    {
        return Err(malformed("File selections require nonempty literal filenames, without commas, glob patterns or interpolation"));
    }
    Ok(trim(value).to_owned())
}
fn split(value: &str) -> Result<Vec<String>, Error> {
    if value.is_empty() {
        Ok(vec![])
    } else {
        value.split(',').map(filename).collect()
    }
}
// Lexical normalization, without touching the filesystem or resolving symlinks.
fn normalize(value: &str) -> String {
    let mut parts = Vec::new();
    for part in value.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            ".." if value.starts_with('/') => {}
            _ => parts.push(part),
        }
    }
    let mut result = format!(
        "{}{}",
        if value.starts_with('/') { "/" } else { "" },
        parts.join("/")
    );
    if result.is_empty() {
        result.push('.');
    }
    if value.ends_with('/') && !result.ends_with('/') {
        result.push('/');
    }
    result
}
fn prepare(source: &str) -> Result<Document, Error> {
    let doc = parser::parse(source)?;
    for (name, item) in &doc.base.items {
        item.compile(name, doc.base.strict.unwrap_or(false))?;
    }
    for block in doc.blocks.values() {
        for (name, item) in &block.items {
            let mut merged = doc.base.items.get(name).cloned().unwrap_or_default();
            merged.overlay(item);
            merged.compile(name, block.strict.or(doc.base.strict).unwrap_or(false))?;
        }
    }
    Ok(doc)
}
// ECMAScript trim includes BOM and excludes NEXT LINE (unlike Rust's trim).
fn trim(value: &str) -> &str {
    value.trim_matches(|c| {
        matches!(c,
            '\u{0009}'..='\u{000d}' | '\u{0020}' | '\u{00a0}' | '\u{1680}' |
            '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' |
            '\u{205f}' | '\u{3000}' | '\u{feff}'
        )
    })
}
fn integer(value: &str) -> Option<BigInt> {
    let value = trim(value);
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}
fn valid(kind: ValueType, value: &str) -> bool {
    match kind {
        ValueType::Any | ValueType::String => true,
        ValueType::Encrypted => crate::encrypted(value),
        ValueType::Plaintext => !crate::encrypted(value),
        ValueType::Integer | ValueType::Port => integer(value).is_some(),
        ValueType::Boolean => ["true", "false", "1", "0"].contains(&value),
        ValueType::Url => url::Url::parse(value).is_ok(),
        ValueType::Ip => {
            if let Some((address, zone)) = value.split_once('%') {
                address.parse::<std::net::Ipv6Addr>().is_ok()
                    && !zone.is_empty()
                    && zone
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-.:".contains(&c))
            } else {
                value.parse::<IpAddr>().is_ok()
            }
        }
        ValueType::Email => {
            let Some((local, domain)) = value.split_once('@') else {
                return false;
            };
            let labels: Vec<_> = domain.split('.').collect();
            value.len() <= 254
                && local.len() <= 64
                && regex::Regex::new(
                    r"(?i-u)^[a-z0-9!#$%&'*+/=?^_`{|}~-]+(?:\.[a-z0-9!#$%&'*+/=?^_`{|}~-]+)*$",
                )
                .unwrap()
                .is_match(local)
                && labels.len() > 1
                && labels.iter().all(|label| {
                    regex::Regex::new(r"(?i-u)^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$")
                        .unwrap()
                        .is_match(label)
                })
                && regex::Regex::new(r"(?i-u)^(?:[a-z]{2,63}|xn--[a-z0-9-]+)$")
                    .unwrap()
                    .is_match(labels.last().unwrap())
        }
    }
}
