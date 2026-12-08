mod crypto;
mod dotenvtoml;
mod injectsummary;
mod redact;
pub use crypto::{
    ciphertext_to_classic, ciphertext_to_v3, decrypt, derive, encrypt, encrypted,
    encryption_algorithm, keypair, keypair_for_algorithm, private_key_hex, public_key_algorithm,
    public_key_hex, public_key_metadata, public_key_to_classic, public_key_to_v3,
    public_keys_match, ENCRYPTED_PREFIX,
};
pub use dotenvtoml::telemetry as dotenvtoml_telemetry;
pub use dotenvtoml::{
    check, parsedotenvtoml, policy, profile, storagecheck, storagepolicy, CheckResult, Diagnostic,
    KeyPolicy, Policy, PolicyEntry, ProfileOptions, ResolvedPolicy, StdoutPolicy,
    StorageCheckResult, StorageKeyPolicy, StoragePolicy, ValueRules, ValueType,
};
pub use injectsummary::{
    custody_name, injectsummary, injectsummary_sources, injectsummary_with_metadata,
    public_key_display, InjectSummaryFile, InjectSummarySources,
};
pub use redact::redact;

use regex::Regex;
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::PathBuf;
#[cfg(feature = "exec")]
use std::process::Command;

/// Dotenv.toml syntax position. Offset and column count UTF-16 code units, as in Node.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourcePosition {
    pub offset: usize,
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceLocation {
    pub start: SourcePosition,
    pub end: SourcePosition,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Error {
    code: &'static str,
    message: String,
    pub location: Option<SourceLocation>,
}

impl Error {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: format!("[{code}] {}", message.into()),
            location: None,
        }
    }

    pub fn code(&self) -> &str {
        self.code
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Keypair {
    pub private_key: String,
    pub public_key: String,
}

#[derive(Clone, Debug, Default)]
pub struct ExpandOptions {
    pub process_env: HashMap<String, String>,
    pub running_parsed: HashMap<String, String>,
    pub overload: bool,
}

#[cfg(feature = "expand")]
pub fn expand(value: &str, options: &ExpandOptions) -> String {
    let mut env = options.running_parsed.clone();
    env.extend(options.process_env.clone());
    if options.overload {
        env = options.process_env.clone();
        env.extend(options.running_parsed.clone());
    }

    let expression = Regex::new(
        r"(?x)
        \$\{([A-Za-z_][A-Za-z0-9_]*)(?:(:\+|\+|:-|-)([^}]*))?\}
        |
        \$([A-Za-z_][A-Za-z0-9_]*)
        ",
    )
    .unwrap();

    let mut output = value.to_owned();
    for _ in 0..100 {
        let Some(capture) = expression.captures(&output) else {
            break;
        };
        let whole = capture.get(0).unwrap();
        if whole.start() > 0 && output.as_bytes()[whole.start() - 1] == b'\\' {
            let tail = &output[whole.end()..];
            if expression.find(tail).is_none() {
                break;
            }
            let protected = format!("{}\u{0}", &output[..whole.start()]);
            output = format!("{protected}{}{}", whole.as_str(), tail);
            continue;
        }
        let name = capture.get(1).or_else(|| capture.get(4)).unwrap().as_str();
        let operator = capture.get(2).map(|value| value.as_str());
        let alternative = capture.get(3).map_or("", |value| value.as_str());
        let existing = env.get(name);
        let replacement = match operator {
            Some(":-") => existing
                .filter(|value| !value.is_empty())
                .map_or(alternative, String::as_str),
            Some("-") => existing.map_or(alternative, String::as_str),
            Some(":+") => {
                if existing.is_some_and(|value| !value.is_empty()) {
                    alternative
                } else {
                    ""
                }
            }
            Some("+") => {
                if existing.is_some() {
                    alternative
                } else {
                    ""
                }
            }
            _ => existing.map_or("", String::as_str),
        }
        .to_owned();
        let range = whole.range();
        output.replace_range(range, &replacement);
    }
    output.replace('\0', "")
}

#[derive(Clone, Debug, Default)]
pub struct EvaluateOptions {
    pub process_env: HashMap<String, String>,
    pub running_parsed: HashMap<String, String>,
}

#[cfg(feature = "exec")]
pub fn evaluate(value: &str, options: &EvaluateOptions) -> Result<String, Error> {
    evaluate_commands(value, options, true).map(|(output, _, _)| output)
}

/// Runs each `$(...)` once, never scanning command output, and reports whether
/// any command ran. A `$(` preceded by
/// an odd number of backslashes is escaped: it stays literal, minus one backslash.
/// With `run` false, substitutions are left as text and reported as skipped.
fn evaluate_commands(
    value: &str,
    options: &EvaluateOptions,
    run: bool,
) -> Result<(String, bool, bool), Error> {
    let mut output = value.to_owned();
    let mut ran = false;
    let mut skipped = false;
    let mut cursor = 0;
    while let Some(offset) = output[cursor..].find("$(") {
        let start = cursor + offset;
        let backslashes = output[..start]
            .bytes()
            .rev()
            .take_while(|byte| *byte == b'\\')
            .count();
        if backslashes % 2 == 1 {
            output.remove(start - 1);
            cursor = start + 1;
            continue;
        }
        let Some(end) = find_substitution_end(&output, start + 2) else {
            break;
        };
        if !run {
            skipped = true;
            cursor = end;
            continue;
        }
        let replacement = run_command(&output[start + 2..end - 1], options)?;
        output.replace_range(start..end, &replacement);
        ran = true;
        cursor = start + replacement.len();
    }
    Ok((output, ran, skipped))
}

#[cfg(feature = "exec")]
fn run_command(command: &str, options: &EvaluateOptions) -> Result<String, Error> {
    let mut process = Command::new("sh");
    process.arg("-c").arg(command);
    for (key, value) in options
        .process_env
        .iter()
        .chain(options.running_parsed.iter())
    {
        process.env(key, value);
    }
    let result = process.output().map_err(|error| {
        Error::new(
            "COMMAND_SUBSTITUTION_FAILED",
            format!("could not evaluate command '{command}': {error}"),
        )
    })?;
    if !result.status.success() {
        return Err(Error::new(
            "COMMAND_SUBSTITUTION_FAILED",
            format!("could not evaluate command '{command}'"),
        ));
    }
    Ok(String::from_utf8_lossy(&result.stdout)
        .trim_end_matches(['\r', '\n'])
        .to_owned())
}

/// Builds without the `exec` feature never run commands.
#[cfg(not(feature = "exec"))]
fn run_command(command: &str, _options: &EvaluateOptions) -> Result<String, Error> {
    Err(Error::new(
        "COMMAND_SUBSTITUTION_FAILED",
        format!("could not evaluate command '{command}': this build does not include exec"),
    ))
}

#[cfg(feature = "expand")]
fn expand_value(
    value: &str,
    enabled: bool,
    running: &HashMap<String, String>,
    options: &ParseOptions,
) -> String {
    if !enabled {
        return value.to_owned();
    }
    expand(
        value,
        &ExpandOptions {
            process_env: options.process_env.clone(),
            running_parsed: running.clone(),
            overload: options.overload,
        },
    )
}

/// Builds without the `expand` feature load `${VAR}` and `$VAR` as text.
#[cfg(not(feature = "expand"))]
fn expand_value(
    value: &str,
    _enabled: bool,
    _running: &HashMap<String, String>,
    _options: &ParseOptions,
) -> String {
    value.to_owned()
}

fn find_substitution_end(value: &str, mut index: usize) -> Option<usize> {
    let bytes = value.as_bytes();
    let mut depth = 1;
    let mut quote = None;
    while index < bytes.len() {
        let character = bytes[index] as char;
        if let Some(active) = quote {
            if character == active {
                quote = None;
            } else if character == '\\' {
                index += 1;
            }
        } else {
            match character {
                '\'' | '"' | '`' => quote = Some(character),
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(index + 1);
                    }
                }
                '\\' => index += 1,
                _ => {}
            }
        }
        index += 1;
    }
    None
}

#[derive(Clone, Debug, Default)]
pub struct ScanOptions {
    pub include_keys: Vec<String>,
    pub exclude_keys: Vec<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ScanResult {
    pub scanned: HashMap<String, Vec<String>>,
    /// Compatibility copy of scanned; subsequent mutations are independent.
    pub parsed: HashMap<String, Vec<String>>,
    pub comments: HashMap<String, Vec<Option<String>>>,
}

pub fn matches(value: &str, patterns: &[&str], ignored: &[&str]) -> bool {
    !ignored.iter().any(|pattern| wildcard(value, pattern))
        && (patterns.is_empty() || patterns.iter().any(|pattern| wildcard(value, pattern)))
}

/// Creates a dotenvx-compatible matcher. Rust requires the raw identifier
/// spelling `r#match` because `match` is a language keyword.
pub fn r#match<'a>(patterns: &'a [&'a str], ignored: &'a [&'a str]) -> impl Fn(&str) -> bool + 'a {
    move |value| matches(value, patterns, ignored)
}

fn matches_owned(value: &str, patterns: &[String], ignored: &[String]) -> bool {
    let patterns = patterns.iter().map(String::as_str).collect::<Vec<_>>();
    let ignored = ignored.iter().map(String::as_str).collect::<Vec<_>>();
    matches(value, &patterns, &ignored)
}

fn wildcard(value: &str, pattern: &str) -> bool {
    let regex = format!(
        "^{}$",
        regex::escape(pattern)
            .replace(r"\*", ".*")
            .replace(r"\?", ".")
    );
    Regex::new(&regex).unwrap().is_match(value)
}

pub fn scan(src: &str, options: &ScanOptions) -> ScanResult {
    let normalized = src.replace("\r\n", "\n").replace('\r', "\n");
    let mut result = ScanResult::default();
    let mut lines = normalized.lines().peekable();

    while let Some(line) = lines.next() {
        let Some((name, mut raw)) = split_assignment(line) else {
            continue;
        };
        if !matches_owned(&name, &options.include_keys, &options.exclude_keys) {
            continue;
        }

        let quote = raw
            .trim_start()
            .chars()
            .next()
            .filter(|c| "'\"`".contains(*c));
        if let Some(q) = quote {
            while !has_closing_quote(raw.trim_start(), q) {
                let Some(next) = lines.next() else {
                    break;
                };
                raw.push('\n');
                raw.push_str(next);
            }
        }
        let (value, comment) = clean_value(&raw, quote);
        result.scanned.entry(name.clone()).or_default().push(value);
        result.comments.entry(name).or_default().push(comment);
    }
    result.parsed = result.scanned.clone();
    result
}

fn split_assignment(line: &str) -> Option<(String, String)> {
    let mut input = line.trim_start();
    if let Some(rest) = input.strip_prefix("export ") {
        input = rest.trim_start();
    }
    let position = input.find('=').or_else(|| input.find(": "))?;
    let name = input[..position].trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|character| character.is_alphanumeric() || "_.-".contains(character))
    {
        return None;
    }
    let offset = if input[position..].starts_with(": ") {
        2
    } else {
        1
    };
    Some((name.to_owned(), input[position + offset..].to_owned()))
}

fn has_closing_quote(raw: &str, quote: char) -> bool {
    let mut escaped = false;
    let mut count = 0;
    for character in raw.chars() {
        if character == quote && !escaped {
            count += 1;
        }
        escaped = character == '\\' && !escaped;
        if character != '\\' {
            escaped = false;
        }
    }
    count >= 2
}

fn clean_value(raw: &str, quote: Option<char>) -> (String, Option<String>) {
    let input = raw.trim();
    if let Some(quote) = quote {
        let body = &input[1..];
        let mut escaped = false;
        let mut closing = None;
        for (index, character) in body.char_indices() {
            if character == quote && !escaped {
                closing = Some(index);
                break;
            }
            escaped = character == '\\' && !escaped;
            if character != '\\' {
                escaped = false;
            }
        }
        let end = closing.unwrap_or(body.len());
        let mut value = body[..end].to_owned();
        if quote == '\'' {
            value = value.replace("\\'", "'");
        } else if quote == '"' {
            value = value
                .replace("\\n", "\n")
                .replace("\\r", "\r")
                .replace("\\t", "\t");
        }
        let after = body.get(end + quote.len_utf8()..).unwrap_or("").trim();
        let comment = after.strip_prefix('#').map(|value| value.trim().to_owned());
        (value, comment)
    } else {
        let (value, comment) = split_unquoted_comment(input);
        (value.trim().to_owned(), comment)
    }
}

fn split_unquoted_comment(value: &str) -> (&str, Option<String>) {
    if let Some(position) = value.find('#') {
        (
            &value[..position],
            Some(value[position + 1..].trim().to_owned()),
        )
    } else {
        (value, None)
    }
}

pub fn publickeys(src: &str) -> Vec<String> {
    let mut ordered: Vec<(String, String)> = Vec::new();
    for line in src.replace("\r\n", "\n").lines() {
        let Some((name, raw)) = split_assignment(line) else {
            continue;
        };
        if !name.starts_with("DOTENV_PUBLIC_KEY") {
            continue;
        }
        let quote = raw
            .trim_start()
            .chars()
            .next()
            .filter(|c| "'\"`".contains(*c));
        let value = clean_value(&raw, quote).0;
        if let Some((_, existing)) = ordered.iter_mut().find(|(key, _)| key == &name) {
            *existing = value;
        } else {
            ordered.push((name, value));
        }
    }
    ordered.into_iter().map(|(_, value)| value).collect()
}

/// Checks whether stored values are safe, optionally applying a resolved storage policy.
/// Existing ciphertext remains safe even when plaintext is permitted.
pub fn sealed(src: &str, policy: Option<&StoragePolicy>) -> bool {
    scan(src, &Default::default())
        .parsed
        .iter()
        .filter(|(name, _)| {
            let kind = policy
                .and_then(|rules| rules.keys.get(*name).or_else(|| rules.keys.get("*")))
                .map(|entry| entry.storage.r#type);
            let plaintext = match kind {
                Some(ValueType::Plaintext) => true,
                Some(ValueType::Encrypted) => false,
                _ => name.ends_with("_PLAIN"),
            };
            !name.starts_with("DOTENV_PUBLIC_KEY") && !plaintext
        })
        .all(|(_, values)| {
            values.iter().all(|value| {
                value.trim().is_empty()
                    || encrypted(value)
                    || value.starts_with("op://")
                    || value.starts_with("bw://")
            })
        })
}

#[derive(Clone, Debug)]
pub struct KeyringOptions {
    pub process_env: HashMap<String, String>,
    pub ring: HashMap<String, String>,
    pub key_files: Vec<PathBuf>,
}

fn current_process_env() -> HashMap<String, String> {
    std::env::vars_os()
        .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
        .collect()
}

impl Default for KeyringOptions {
    fn default() -> Self {
        Self {
            process_env: current_process_env(),
            ring: HashMap::new(),
            key_files: vec![PathBuf::from(".env.keys")],
        }
    }
}

pub fn keyring(options: &KeyringOptions) -> Result<HashMap<String, String>, Error> {
    let mut ring = options.ring.clone();
    let mut private_keys = Vec::new();
    for path in &options.key_files {
        if let Ok(contents) = fs::read_to_string(path) {
            let scanned = scan(&contents, &Default::default());
            for (name, values) in scanned.parsed {
                if name.starts_with("DOTENV_PRIVATE_KEY") {
                    for value in values {
                        private_keys.extend(value.split(',').map(str::to_owned));
                    }
                }
            }
        }
    }
    for (name, value) in &options.process_env {
        if name.starts_with("DOTENV_PUBLIC_KEY") {
            ring.entry(value.clone()).or_default();
        } else if name.starts_with("DOTENV_PRIVATE_KEY") {
            private_keys.extend(value.split(',').map(str::to_owned));
        }
    }
    for private in private_keys {
        if let Ok(public) = derive(&private) {
            ring.insert(public, private);
        }
    }
    Ok(ring)
}

#[derive(Clone, Debug)]
pub struct ParseOptions {
    pub process_env: HashMap<String, String>,
    pub overload: bool,
    pub include_keys: Vec<String>,
    pub exclude_keys: Vec<String>,
    pub ring: HashMap<String, String>,
    pub key_files: Vec<PathBuf>,
    /// Run `$(...)` command substitution. Off by default: values load as text.
    pub exec: bool,
    /// Per-key overrides of `exec`.
    pub exec_keys: HashMap<String, bool>,
    /// Expand `${VAR}` and `$VAR`. On by default.
    pub expand: bool,
    /// Per-key overrides of `expand`.
    pub expand_keys: HashMap<String, bool>,
}

impl Default for ParseOptions {
    fn default() -> Self {
        let defaults = KeyringOptions::default();
        Self {
            process_env: defaults.process_env,
            overload: false,
            include_keys: Vec::new(),
            exclude_keys: Vec::new(),
            ring: HashMap::new(),
            key_files: defaults.key_files,
            exec: false,
            exec_keys: HashMap::new(),
            expand: true,
            expand_keys: HashMap::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ParseResult<T = String> {
    pub parsed: HashMap<String, T>,
    pub injected: HashMap<String, T>,
    pub existed: HashMap<String, T>,
    pub errors: Vec<Error>,
}

/// Parses dotenv source into string values. The last assignment wins.
///
/// ```
/// use dotenvx_primitives::{parse, ParseOptions};
/// let options = ParseOptions { key_files: vec![], ..Default::default() };
/// let result = parse("HELLO=World\nHELLO=Rust\nEMPTY=", &options);
/// assert_eq!(result.parsed["HELLO"], "Rust");
/// assert_eq!(result.parsed["EMPTY"], "");
/// assert_eq!(result.parsed.get("MISSING"), None);
/// for (key, value) in &result.parsed {
///     println!("{key}={value}");
/// }
/// ```
pub fn parse(src: &str, options: &ParseOptions) -> ParseResult {
    parse_with(src, options, &HashMap::new(), |target, name, value| {
        target.insert(name.to_owned(), value);
    })
}

/// Parses dotenv source into arrays, preserving every assignment per key.
/// Uses the same keyring, expansion, and decryption options as [`parse`].
///
/// ```
/// use dotenvx_primitives::{parsearrays, ParseOptions};
/// let options = ParseOptions { key_files: vec![], ..Default::default() };
/// let result = parsearrays("HELLO=World\nHELLO=Rust\nEMPTY=", &options);
/// assert_eq!(result.parsed["HELLO"], vec!["World", "Rust"]);
/// assert_eq!(result.parsed["EMPTY"], vec![""]);
/// assert_eq!(result.injected["HELLO"], vec!["World", "Rust"]);
/// assert_eq!(result.parsed.get("MISSING"), None);
/// ```
pub fn parsearrays(src: &str, options: &ParseOptions) -> ParseResult<Vec<String>> {
    parse_with::<Vec<String>>(src, options, &HashMap::new(), |target, name, value| {
        target.entry(name.to_owned()).or_default().push(value);
    })
}

/// Parses the original assignments, using server plaintext only for ciphertext
/// assignments at the same positions. Server plaintext is treated as data.
pub fn parse_decrypted_source(
    src: &str,
    decrypted: &str,
    options: &ParseOptions,
) -> Result<ParseResult, Error> {
    let replacements = decrypted_replacements(src, decrypted)?;
    Ok(parse_with(
        src,
        options,
        &replacements,
        |target, name, value| {
            target.insert(name.to_owned(), value);
        },
    ))
}
/// Validates an Armor response and maps original ciphertexts to literal plaintext.
pub fn decrypted_replacements(
    src: &str,
    decrypted: &str,
) -> Result<HashMap<String, String>, Error> {
    let original = ordered_values(src);
    let returned = ordered_values(decrypted);
    let invalid = || Error::new("BAD_REQUEST", "Armor returned an invalid decrypt response");
    if original.len() != returned.len() {
        return Err(invalid());
    }
    let mut replacements = HashMap::new();
    for ((name, ciphertext, _), (returned_name, plaintext, _)) in original.into_iter().zip(returned)
    {
        if name != returned_name || (!encrypted(&ciphertext) && ciphertext != plaintext) {
            return Err(invalid());
        }
        if encrypted(&ciphertext) && ciphertext != plaintext {
            replacements.insert(ciphertext, plaintext);
        }
    }
    Ok(replacements)
}

fn parse_keyring(
    public_keys: &[String],
    options: &ParseOptions,
) -> Result<HashMap<String, String>, Error> {
    if !public_keys
        .iter()
        .any(|key| public_key_metadata(key).1.is_some())
    {
        return keyring(&KeyringOptions {
            process_env: options.process_env.clone(),
            ring: options.ring.clone(),
            key_files: options.key_files.clone(),
        });
    }
    let mut environment = keyring(&KeyringOptions {
        process_env: options.process_env.clone(),
        ring: HashMap::new(),
        key_files: vec![],
    })?;
    let mut files = keyring(&KeyringOptions {
        process_env: HashMap::new(),
        ring: HashMap::new(),
        key_files: options.key_files.clone(),
    })?;
    let mut ring = options.ring.clone();
    for public in public_keys {
        let (core, Some(_)) = public_key_metadata(public) else {
            continue;
        };
        let find = |keys: &HashMap<String, String>| {
            keys.iter().find_map(|(key, private)| {
                (public_keys_match(key, core) && !private.is_empty()).then(|| private.clone())
            })
        };
        if let Some(private) = find(&environment).or_else(|| find(&files)) {
            ring.insert(public.clone(), private);
        }
    }
    // Keep hinted identities separate after selecting environment/file overrides.
    for (core, _) in public_keys
        .iter()
        .map(|key| public_key_metadata(key))
        .filter(|(_, hint)| hint.is_some())
    {
        for keys in [&mut ring, &mut environment, &mut files] {
            keys.retain(|key, _| {
                public_key_metadata(key).1.is_some() || !public_keys_match(key, core)
            });
        }
    }
    ring.extend(files);
    for (public, private) in environment {
        if private.is_empty() {
            ring.entry(public).or_default();
        } else {
            ring.insert(public, private);
        }
    }
    Ok(ring)
}

fn parse_with<T: Default>(
    src: &str,
    options: &ParseOptions,
    server_plaintext: &HashMap<String, String>,
    insert_value: impl Fn(&mut HashMap<String, T>, &str, String),
) -> ParseResult<T> {
    let public_keys = publickeys(src);
    let mut output = ParseResult::default();
    let ring = match parse_keyring(&public_keys, options) {
        Ok(ring) => ring,
        Err(error) => {
            output.errors.push(error);
            return output;
        }
    };
    let mut running = HashMap::new();
    let mut unresolved = Vec::new();
    let mut not_executed = Vec::new();

    for (name, mut value, quote) in ordered_values(src) {
        let preexisting = options.process_env.contains_key(&name) && !options.overload;
        if preexisting {
            value = options.process_env[&name].clone();
        }
        let was_encrypted = encrypted(&value);
        let selected = matches_owned(&name, &options.include_keys, &options.exclude_keys);
        let decrypted_by_server = selected
            && server_plaintext.get(&value).is_some_and(|plaintext| {
                value.clone_from(plaintext);
                true
            });
        if was_encrypted && selected && !decrypted_by_server {
            for public in &public_keys {
                let (core, hint) = public_key_metadata(public);
                let lookup = if hint.is_some() {
                    public.as_str()
                } else {
                    core
                };
                if let Some(private) = ring.get(lookup).filter(|value| !value.is_empty()) {
                    if let Ok(plain) = decrypt(private, &value) {
                        value = plain;
                        break;
                    }
                }
            }
            if encrypted(&value) {
                for private in ring.values().filter(|value| !value.is_empty()) {
                    if let Ok(plain) = decrypt(private, &value) {
                        value = plain;
                        break;
                    }
                }
            }
            if encrypted(&value) && !unresolved.contains(&name) {
                unresolved.push(name.clone());
            }
        }

        // Values from the environment are data: never run or expand them.
        let from_file = !preexisting;
        let mut evaluated = false;
        if from_file && !decrypted_by_server && !encrypted(&value) && quote != Some('\'') {
            let exec = cfg!(feature = "exec")
                && options
                    .exec_keys
                    .get(&name)
                    .copied()
                    .unwrap_or(options.exec);
            if let Ok((next, ran, skipped)) = evaluate_commands(
                &value,
                &EvaluateOptions {
                    process_env: options.process_env.clone(),
                    running_parsed: running.clone(),
                },
                exec,
            ) {
                // A value holding a command loads as text, so it is not expanded either.
                evaluated = ran || skipped;
                if skipped && !not_executed.contains(&name) {
                    not_executed.push(name.clone());
                }
                value = next;
            }
        }

        if from_file
            && !decrypted_by_server
            && !encrypted(&value)
            && quote != Some('\'')
            && !evaluated
        {
            let expand = options
                .expand_keys
                .get(&name)
                .copied()
                .unwrap_or(options.expand);
            value = expand_value(&value, expand, &running, options).replace("\\$", "$");
        }
        running.insert(name.clone(), value.clone());
        insert_value(&mut output.parsed, &name, value.clone());

        let decrypted_preexisting =
            preexisting && was_encrypted && (decrypted_by_server || !encrypted(&value));
        if preexisting && !decrypted_preexisting {
            insert_value(
                &mut output.existed,
                &name,
                options.process_env[&name].clone(),
            );
        } else {
            insert_value(&mut output.injected, &name, value);
        }
    }

    if !unresolved.is_empty() {
        output.errors.push(Error::new(
            "DECRYPTION_FAILED",
            format!("could not decrypt {}", unresolved.join(", ")),
        ));
    }
    if !not_executed.is_empty() {
        let verb = if not_executed.len() == 1 {
            "contains $(...) and was"
        } else {
            "contain $(...) and were"
        };
        output.errors.push(Error::new(
            "EXEC_DISABLED",
            format!("{} {verb} loaded as text", not_executed.join(", ")),
        ));
    }
    output
}

fn ordered_values(src: &str) -> Vec<(String, String, Option<char>)> {
    let mut output = Vec::new();
    let normalized = src.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = normalized.lines().peekable();
    while let Some(line) = lines.next() {
        let Some((name, mut raw)) = split_assignment(line) else {
            continue;
        };
        let quote = raw
            .trim_start()
            .chars()
            .next()
            .filter(|c| "'\"`".contains(*c));
        if let Some(q) = quote {
            while !has_closing_quote(raw.trim_start(), q) {
                let Some(next) = lines.next() else {
                    break;
                };
                raw.push('\n');
                raw.push_str(next);
            }
        }
        output.push((name, clean_value(&raw, quote).0, quote));
    }
    output
}

pub fn upsert(src: &str, key: &str, replacements: &[&str]) -> Result<String, Error> {
    let line_ending = if src.contains("\r\n") { "\r\n" } else { "\n" };
    let normalized = src.replace("\r\n", "\n");
    let lines = normalized
        .split('\n')
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let mut output_lines = Vec::new();
    let mut replacement_index = 0;
    let mut found = false;

    let mut index = 0;
    while index < lines.len() {
        let line = &lines[index];
        let Some((name, _)) = split_assignment(line) else {
            output_lines.push(line.clone());
            index += 1;
            continue;
        };
        if name != key {
            output_lines.push(line.clone());
            index += 1;
            continue;
        }
        found = true;
        let value = replacements
            .get(replacement_index)
            .or_else(|| replacements.first())
            .copied()
            .unwrap_or("");
        replacement_index += 1;
        let raw = line
            .split_once('=')
            .map_or("", |(_, value)| value.trim_start());
        if let Some(quote) = raw.chars().next().filter(|c| "'\"`".contains(*c)) {
            if !has_closing_quote(raw, quote) {
                index += 1;
                while index < lines.len() {
                    if lines[index].contains(quote) {
                        break;
                    }
                    index += 1;
                }
            }
        }
        output_lines.push(replace_line_value(line, key, value));
        index += 1;
    }

    let mut output = output_lines.join("\n");
    if !found {
        let new_value = replacements.first().copied().unwrap_or("");
        if output.is_empty() {
            output = format!("{key}=\"{new_value}\"\n");
        } else if output.ends_with('\n') {
            output.push_str(&format!("{key}=\"{new_value}\"\n"));
        } else {
            output.push_str(&format!("\n{key}=\"{new_value}\""));
        }
    }
    if line_ending == "\r\n" {
        output = output.replace('\n', "\r\n");
    }
    Ok(output)
}

pub fn remove(src: &str, key: &str) -> String {
    let line_ending = if src.contains("\r\n") { "\r\n" } else { "\n" };
    let normalized = src.replace("\r\n", "\n").replace('\r', "\n");
    let ends_with_newline = normalized.ends_with('\n');
    let mut lines = normalized
        .split('\n')
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if ends_with_newline {
        lines.pop();
    }

    let mut output_lines = Vec::new();
    let mut index = 0;
    let mut removed = false;

    while index < lines.len() {
        let line = &lines[index];
        let Some((name, raw)) = split_assignment(line) else {
            output_lines.push(line.clone());
            index += 1;
            continue;
        };
        if name != key {
            output_lines.push(line.clone());
            index += 1;
            continue;
        }

        removed = true;
        let mut raw = raw;
        let trimmed = raw.trim_start();
        if let Some(quote) = trimmed.chars().next().filter(|c| "'\"`".contains(*c)) {
            if !has_closing_quote(trimmed, quote) {
                index += 1;
                while index < lines.len() {
                    raw.push('\n');
                    raw.push_str(&lines[index]);
                    if has_closing_quote(raw.trim_start(), quote) {
                        break;
                    }
                    index += 1;
                }
            }
        }
        index += 1;
    }

    if !removed {
        return src.to_owned();
    }

    let mut output = output_lines.join("\n");
    if ends_with_newline && !output.is_empty() {
        output.push('\n');
    }
    if line_ending == "\r\n" {
        output = output.replace('\n', "\r\n");
    }
    output
}

fn replace_line_value(line: &str, key: &str, value: &str) -> String {
    let Some(equal) = line.find('=') else {
        return line.to_owned();
    };
    let leading_len = line.len() - line.trim_start().len();
    let leading = &line[..leading_len];
    let after_leading = &line[leading_len..];
    let export = if after_leading.starts_with("export ") {
        "export "
    } else {
        ""
    };
    let prefix = format!("{leading}{export}{key}=");
    let raw = line[equal + 1..].trim_start();
    let quote = raw.chars().next().filter(|c| "'\"`".contains(*c));
    if let Some(quote) = quote {
        let output_quote = if value.contains(quote) {
            ['\'', '"', '`']
                .into_iter()
                .find(|candidate| !value.contains(*candidate))
                .unwrap_or(quote)
        } else {
            quote
        };
        format!("{prefix}{output_quote}{value}{output_quote}")
    } else {
        format!("{prefix}{value}")
    }
}
