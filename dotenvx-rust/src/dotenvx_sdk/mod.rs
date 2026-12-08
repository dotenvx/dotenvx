//! Shared environment loading for the CLI and language adapters. No logging,
//! process exits, or host-environment mutation. Stored-key custody can be delegated.
mod errors;
mod keys;
pub mod output;
mod policy;
mod references;
pub use policy::{read_config, CONFIG_FILENAMES};
mod sdk_resolve;
mod selection;
#[doc(hidden)]
pub mod subprocess;
#[cfg(feature = "events")]
pub mod telemetry;
pub use selection::find_file;
#[doc(hidden)]
pub use selection::resolve as select_sources;

use dotenvx_primitives::{parse, ParseOptions};
pub use errors::{format_error, MISSING_REQUIRED_ARGUMENT};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::{fs, io};

#[derive(Clone, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Source {
    File(String),
    Inline(String),
    /// A source already read by the host, with a filename for policy and custody.
    Named {
        path: String,
        contents: String,
    },
}

#[derive(Deserialize)]
#[serde(default)]
pub struct LoadOptions {
    pub convention: Option<String>,
    pub environment_name: Option<String>,
    pub implicit_files: bool,
    pub search_upwards: bool,
    pub sources: Vec<Source>,
    pub cwd: PathBuf,
    pub process_env: HashMap<String, String>,
    pub key_files: Option<Vec<PathBuf>>,
    /// Host-resolved standalone CLI for delegated custody (e.g. the npm binary).
    pub custody_cli: Option<PathBuf>,
    pub overload: bool,
    pub strict: bool,
    pub ignore: Vec<String>,
    /// Compatibility for SDKs which also search <filename>.keys.
    pub adjacent_keys: bool,
    /// Resolve secret references through enabled provider CLIs.
    pub resolve_references: bool,
    pub no_1password: bool,
    pub no_bitwarden: bool,
    /// Run `$(...)` command substitution. Overrides DOTENV_EXEC and Dotenv.toml `exec`.
    pub exec: Option<bool>,
    /// Expand `${VAR}` and `$VAR`. Overrides DOTENV_EXPAND and Dotenv.toml `expand`.
    pub expand: Option<bool>,
}

impl Default for LoadOptions {
    fn default() -> Self {
        Self {
            convention: None,
            environment_name: None,
            implicit_files: true,
            search_upwards: false,
            sources: Vec::new(),
            cwd: PathBuf::from("."),
            process_env: HashMap::new(),
            key_files: None,
            custody_cli: None,
            overload: false,
            strict: false,
            ignore: Vec::new(),
            adjacent_keys: false,
            resolve_references: false,
            no_1password: false,
            no_bitwarden: false,
            exec: None,
            expand: None,
        }
    }
}

#[derive(Clone, Serialize)]
pub struct Diagnostic {
    pub code: String,
    pub message: String,
    pub strict: bool,
    pub path: Option<String>,
}

#[derive(Serialize)]
pub struct FileRecord {
    pub filepath: String,
    pub public_keys: Vec<String>,
    pub key_custodies: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parsed: Option<HashMap<String, String>>,
}

#[derive(Default, Serialize)]
pub struct Loaded {
    #[serde(skip)]
    cwd: PathBuf,
    pub strict: bool,
    pub fatal: bool,
    pub environment: HashMap<String, String>,
    pub values: HashMap<String, String>,
    pub keys: HashSet<String>,
    pub injected: HashMap<String, String>,
    pub files: Vec<FileRecord>,
    pub secrets: Vec<String>,
    pub diagnostics: Vec<Diagnostic>,
    pub error_count: usize,
}

/// Resolves quiet mode, with the legacy setting used only if DOTENV_QUIET is absent.
pub fn quiet(primary: Option<&str>, legacy: Option<&str>) -> bool {
    primary.or(legacy) == Some("true")
}

impl LoadOptions {
    /// The option, else DOTENV_EXEC (or DOTENV_CONFIG_EXEC). None defers to Dotenv.toml.
    pub fn exec(&self) -> Option<bool> {
        self.exec
            .or_else(|| self.env_flag(["DOTENV_EXEC", "DOTENV_CONFIG_EXEC"]))
    }

    /// The option, else DOTENV_EXPAND (or DOTENV_CONFIG_EXPAND). None defers to Dotenv.toml.
    pub fn expand(&self) -> Option<bool> {
        self.expand
            .or_else(|| self.env_flag(["DOTENV_EXPAND", "DOTENV_CONFIG_EXPAND"]))
    }

    fn env_flag(&self, names: [&str; 2]) -> Option<bool> {
        names.iter().find_map(
            |name| match self.process_env.get(*name).map(String::as_str) {
                Some("true") => Some(true),
                Some("false") => Some(false),
                _ => None,
            },
        )
    }

    pub fn quiet(&self) -> bool {
        quiet(
            self.process_env.get("DOTENV_QUIET").map(String::as_str),
            self.process_env
                .get("DOTENV_CONFIG_QUIET")
                .map(String::as_str),
        )
    }
}

impl Loaded {
    pub fn inject_summary(&self) -> String {
        let files: Vec<_> = self
            .files
            .iter()
            .map(|file| dotenvx_primitives::InjectSummaryFile {
                filepath: Path::new(&file.filepath)
                    .strip_prefix(&self.cwd)
                    .map(|path| path.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| file.filepath.clone()),
                public_keys: file.public_keys.clone(),
                key_custodies: file.key_custodies.clone(),
            })
            .collect();
        dotenvx_primitives::injectsummary_with_metadata(self.injected.len(), &files)
    }
}

impl Diagnostic {
    fn fatal(message: String) -> Self {
        let code = message
            .strip_prefix('[')
            .and_then(|text| text.split_once(']'))
            .map(|(code, _)| code.to_owned())
            .unwrap_or_default();
        Self {
            code,
            message,
            strict: true,
            path: None,
        }
    }
}

impl Loaded {
    /// Show a non-fatal notice without counting it as an error.
    fn warn(&mut self, warning: Diagnostic, reporter: &mut impl FnMut(&Diagnostic)) {
        reporter(&warning);
        self.diagnostics.push(warning);
    }

    fn report(&mut self, error: Diagnostic, reporter: &mut impl FnMut(&Diagnostic)) -> bool {
        self.fatal |= error.strict;
        self.error_count += 1;
        reporter(&error);
        self.diagnostics.push(error);
        self.fatal
    }
}

pub fn load(options: &LoadOptions) -> Loaded {
    load_with_reporter(options, |_| {})
}

/// The optional reporter supports live CLI diagnostics without imposing any
/// presentation on embedded callers. Strict failure returns before further work.
pub fn load_with_reporter(options: &LoadOptions, reporter: impl FnMut(&Diagnostic)) -> Loaded {
    load_inner(options, reporter, Custody::Delegated)
}

/// Load inside the CLI using its configured local key files.
pub fn load_in_process(options: &LoadOptions, reporter: impl FnMut(&Diagnostic)) -> Loaded {
    load_inner(options, reporter, Custody::InProcess(None))
}

/// A host-supplied key and its display label. Keys stay in the parser's keyring.
pub struct CustodyKey<T = &'static str> {
    pub private_key: String,
    pub custody: T,
}

type KeyProvider<'a> = dyn FnMut(&str) -> Option<CustodyKey> + 'a;

/// A safe diagnostic from a host-supplied custody backend.
pub struct CustodyError<T = &'static str> {
    pub code: T,
    pub message: T,
}

type FallibleKeyProvider<'a> = dyn FnMut(&str) -> Result<Option<CustodyKey>, CustodyError> + 'a;

/// Let a host resolve missing keys without adding any custody backend to the loader.
pub fn load_with_key_provider(
    options: &LoadOptions,
    reporter: impl FnMut(&Diagnostic),
    provider: &mut KeyProvider<'_>,
) -> Loaded {
    load_with_fallible_key_provider(options, reporter, &mut |public| Ok(provider(public)))
}

pub fn load_with_fallible_key_provider(
    options: &LoadOptions,
    reporter: impl FnMut(&Diagnostic),
    provider: &mut FallibleKeyProvider<'_>,
) -> Loaded {
    load_with_custody_provider(options, reporter, &mut |public, _| {
        provider(public).map(|key| key.map(CustodyResolution::Key))
    })
}

#[doc(hidden)]
pub const CUSTODY_SOURCE_LIMIT: u64 = 8 * 1024 * 1024;

pub enum CustodyResolution<T = &'static str> {
    Key(CustodyKey<T>),
    DecryptedSource(String),
}

type CustodyProvider<'a> =
    dyn FnMut(&str, &str) -> Result<Option<CustodyResolution>, CustodyError> + 'a;

pub fn load_with_custody_provider(
    options: &LoadOptions,
    reporter: impl FnMut(&Diagnostic),
    provider: &mut CustodyProvider<'_>,
) -> Loaded {
    load_inner(options, reporter, Custody::InProcess(Some(provider)))
}

enum Custody<'a, 'b> {
    Delegated,
    InProcess(Option<&'a mut CustodyProvider<'b>>),
}

fn load_inner(
    options: &LoadOptions,
    mut reporter: impl FnMut(&Diagnostic),
    mut custody: Custody<'_, '_>,
) -> Loaded {
    let mut result = Loaded {
        cwd: options.cwd.clone(),
        environment: options.process_env.clone(),
        ..Default::default()
    };
    let settings = match policy::read(&options.cwd) {
        Ok(settings) => settings,
        Err(message) => {
            result.report(Diagnostic::fatal(message), &mut reporter);
            return result;
        }
    };
    result.strict = options.strict || settings.strict;
    let selection = match selection::resolve(options) {
        Ok(selection) => selection,
        Err(message) => {
            result.report(Diagnostic::fatal(message), &mut reporter);
            return result;
        }
    };
    let mut ignored_codes = options.ignore.clone();
    if let Some(value) = options
        .process_env
        .get("DOTENV_IGNORE")
        .or_else(|| options.process_env.get("DOTENV_CONFIG_IGNORE"))
    {
        ignored_codes.push(value.clone());
    }
    let ignored: HashSet<_> = ignored_codes
        .iter()
        .flat_map(|codes| codes.split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut parser = ParseOptions {
        process_env: options.process_env.clone(),
        overload: options.overload,
        // Never inherit process-global key files or env from ParseOptions::default.
        key_files: Vec::new(),
        ring: HashMap::new(),
        include_keys: Vec::new(),
        exclude_keys: Vec::new(),
        exec: options.exec().unwrap_or(settings.exec),
        exec_keys: if options.exec().is_some() {
            HashMap::new()
        } else {
            settings.exec_keys.clone()
        },
        expand: options.expand().unwrap_or(settings.expand),
        expand_keys: if options.expand().is_some() {
            HashMap::new()
        } else {
            settings.expand_keys.clone()
        },
    };
    let policy_files: Vec<_> = selection
        .sources
        .iter()
        .filter_map(|s| match s {
            Source::File(path) | Source::Named { path, .. } => Some(
                Path::new(path)
                    .strip_prefix(&options.cwd)
                    .unwrap_or(Path::new(path))
                    .to_string_lossy()
                    .into_owned(),
            ),
            Source::Inline(_) => None,
        })
        .collect();
    let mut resolved_key_files = HashMap::new();
    for source in &selection.sources {
        let (contents, filename) = match source {
            Source::File(filename) => {
                let path = resolve(&options.cwd, filename);
                match fs::read_to_string(&path) {
                    Ok(contents) => (contents, Some(filename.as_str())),
                    Err(error) => {
                        if selection.optional
                            && error.kind() == io::ErrorKind::NotFound
                            && !result.strict
                        {
                            continue;
                        }
                        let missing = matches!(
                            error.kind(),
                            io::ErrorKind::NotFound | io::ErrorKind::IsADirectory
                        );
                        let code = if missing {
                            "MISSING_ENV_FILE"
                        } else if error.kind() == io::ErrorKind::PermissionDenied {
                            "EACCES"
                        } else {
                            ""
                        };
                        if ignored.contains(code) {
                            continue;
                        }
                        let message = if missing {
                            format_error(code, &format!("missing file ({filename})"))
                        } else {
                            error.to_string()
                        };
                        if result.report(
                            Diagnostic {
                                code: code.into(),
                                message,
                                strict: result.strict,
                                path: Some(filename.clone()),
                            },
                            &mut reporter,
                        ) {
                            return result;
                        }
                        continue;
                    }
                }
            }
            Source::Inline(contents) => (contents.clone(), None),
            Source::Named { path, contents } => (contents.clone(), Some(path.as_str())),
        };
        parser.key_files = local_key_files(options, filename);
        let contents = contents.trim_start_matches('\u{feff}');
        parser.ring.clear();
        let mut custodies = HashMap::new();
        if options.resolve_references {
            let declared = dotenvx_primitives::publickeys(contents);
            let environment = keys::environment_keys(&parser.process_env);
            let needs_key_file = declared.is_empty()
                || declared.iter().any(|public| {
                    dotenvx_primitives::public_key_metadata(public).1.is_none()
                        || !keys::has_environment_key(&environment, public)
                });
            for path in parser.key_files.iter().filter(|_| needs_key_file) {
                let keys = resolved_key_files.entry(path.clone()).or_insert_with(|| {
                    let mut keys = HashMap::new();
                    for resolved in keys::resolve_file(path, options) {
                        match resolved {
                            Ok((public, private)) => {
                                keys.insert(public, private);
                            }
                            Err(error) if !ignored.contains(error.code.as_str()) => {
                                if result.report(
                                    Diagnostic {
                                        message: format_error(&error.code, &error.message),
                                        code: error.code,
                                        strict: result.strict,
                                        path: Some(path.to_string_lossy().into_owned()),
                                    },
                                    &mut reporter,
                                ) {
                                    break;
                                }
                            }
                            Err(_) => {}
                        }
                    }
                    keys
                });
                if result.fatal {
                    return result;
                }
                for (public, private) in keys {
                    if let Some(header) = declared
                        .iter()
                        .find(|header| dotenvx_primitives::public_keys_match(header, public))
                    {
                        parser.ring.insert(header.clone(), private.clone());
                        custodies.insert(header.clone(), "env-keys".into());
                    } else {
                        parser.ring.insert(public.clone(), private.clone());
                        custodies.insert(public.clone(), "env-keys".into());
                    }
                }
            }
        }
        let mut decrypted = None;
        let mut missing_custody_keys = 0;
        if !matches!(custody, Custody::InProcess(None)) {
            custodies.extend(keys::resolve(contents, &mut parser, &mut |public| {
                if result.fatal || decrypted.is_some() {
                    return None;
                }
                let lookup = match &mut custody {
                    Custody::Delegated => sdk_resolve::lookup(options, filename, public, contents),
                    Custody::InProcess(Some(provider)) => provider(public, contents)
                        .map(|resolution| {
                            resolution.map(|resolution| match resolution {
                                CustodyResolution::Key(key) => CustodyResolution::Key(CustodyKey {
                                    private_key: key.private_key,
                                    custody: key.custody.into(),
                                }),
                                CustodyResolution::DecryptedSource(source) => {
                                    CustodyResolution::DecryptedSource(source)
                                }
                            })
                        })
                        .map_err(|error| CustodyError {
                            code: error.code.into(),
                            message: error.message.into(),
                        }),
                    Custody::InProcess(None) => unreachable!(),
                };
                match lookup {
                    Ok(Some(CustodyResolution::Key(key))) => Some(key),
                    Ok(Some(CustodyResolution::DecryptedSource(source))) => {
                        if matches!(
                            dotenvx_primitives::public_key_metadata(public).1,
                            None | Some("armor" | "armored" | "enclaved")
                        ) {
                            decrypted = Some((public.to_owned(), source));
                        }
                        None
                    }
                    Ok(None) => None,
                    Err(error) => {
                        if error.code == "PRIVATE_KEY_NOT_FOUND" {
                            missing_custody_keys += 1;
                        }
                        if !ignored.contains(error.code.as_str()) {
                            result.report(
                                Diagnostic {
                                    message: format_error(&error.code, &error.message),
                                    code: error.code,
                                    strict: result.strict,
                                    path: filename.map(str::to_owned),
                                },
                                &mut reporter,
                            );
                        }
                        None
                    }
                }
            }));
            if result.fatal {
                return result;
            }
        }
        let parsed = if let Some((public, source)) = &decrypted {
            match dotenvx_primitives::parse_decrypted_source(contents, source, &parser) {
                Ok(parsed) => {
                    custodies.insert(public.clone(), "armor".into());
                    parsed
                }
                Err(error) => {
                    if !ignored.contains(error.code())
                        && result.report(
                            Diagnostic {
                                code: error.code().into(),
                                message: format_error(error.code(), &error.to_string()),
                                strict: result.strict,
                                path: filename.map(str::to_owned),
                            },
                            &mut reporter,
                        )
                    {
                        return result;
                    }
                    parse(contents, &parser)
                }
            }
        } else {
            parse(contents, &parser)
        };
        if let Some(filename) = filename {
            let mut record = keys::metadata(filename.to_owned(), contents, &parser, &custodies);
            if matches!(source, Source::Named { .. }) {
                record.parsed = Some(parsed.parsed.clone());
            }
            result.files.push(record);
        }
        // A missing key for every declared custody already explains decryption failure.
        // Keep generic failures when another key was available (for example, corrupt ciphertext).
        let all_custody_keys_missing = missing_custody_keys > 0
            && missing_custody_keys == dotenvx_primitives::publickeys(contents).len();
        for error in parsed.errors {
            if all_custody_keys_missing && error.code() == "DECRYPTION_FAILED" {
                continue;
            }
            if ignored.contains(error.code()) {
                continue;
            }
            if error.code() == "EXEC_DISABLED" && !result.strict {
                result.warn(
                    Diagnostic {
                        code: error.code().into(),
                        message: format_error(error.code(), &error.to_string()),
                        strict: false,
                        path: filename.map(str::to_owned),
                    },
                    &mut reporter,
                );
                continue;
            }
            if result.report(
                Diagnostic {
                    code: error.code().into(),
                    message: format_error(error.code(), &error.to_string()),
                    strict: result.strict,
                    path: filename.map(str::to_owned),
                },
                &mut reporter,
            ) {
                return result;
            }
        }
        result.keys.extend(parsed.parsed.keys().cloned());
        for (key, value) in parsed.injected {
            let value = match references::resolve(options, &key, &value) {
                Ok(resolved) => resolved.unwrap_or(value),
                Err(error) => {
                    if !ignored.contains(error.code.as_str())
                        && result.report(
                            Diagnostic {
                                message: format_error(&error.code, &error.message),
                                code: error.code,
                                strict: result.strict,
                                path: filename.map(str::to_owned),
                            },
                            &mut reporter,
                        )
                    {
                        return result;
                    }
                    value
                }
            };
            if key.is_empty() || key.contains(['=', '\0']) || value.contains('\0') {
                result.report(
                    Diagnostic {
                        code: String::new(),
                        message: "[dotenvx] invalid environment variable".into(),
                        strict: true,
                        path: filename.map(str::to_owned),
                    },
                    &mut reporter,
                );
                return result;
            }
            parser.process_env.insert(key.clone(), value.clone());
            result.injected.insert(key, value);
        }
    }
    result.environment = parser.process_env;
    result.values = result
        .keys
        .iter()
        .filter_map(|key| {
            result
                .environment
                .get(key)
                .map(|v| (key.clone(), v.clone()))
        })
        .collect();
    match settings.evaluate(&result.environment, &result.keys, &policy_files) {
        Ok(evaluation) => {
            result.secrets = evaluation.secrets;
            for error in evaluation.diagnostics {
                if ignored.contains(error.code.as_str()) {
                    continue;
                }
                if result.report(
                    Diagnostic {
                        code: error.code.clone(),
                        message: format_error(&error.code, &error.message),
                        strict: options.strict || error.strict,
                        path: None,
                    },
                    &mut reporter,
                ) {
                    break;
                }
            }
        }
        Err(message) => {
            result.report(Diagnostic::fatal(message), &mut reporter);
        }
    }
    result
}

fn resolve(cwd: &Path, path: impl AsRef<Path>) -> PathBuf {
    cwd.join(path)
}

fn local_key_files(options: &LoadOptions, filename: Option<&str>) -> Vec<PathBuf> {
    match &options.key_files {
        Some(paths) => paths
            .iter()
            .map(|p| {
                let path = resolve(&options.cwd, p);
                if path.is_dir() {
                    path.join(".env.keys")
                } else {
                    path
                }
            })
            .collect(),
        None => {
            let path = filename.map(|f| resolve(&options.cwd, f));
            let mut paths = Vec::new();
            if options.adjacent_keys {
                if let Some(path) = &path {
                    paths.push(PathBuf::from(format!("{}.keys", path.display())));
                }
            }
            paths.push(
                path.as_deref()
                    .and_then(Path::parent)
                    .unwrap_or(&options.cwd)
                    .join(".env.keys"),
            );
            paths.dedup();
            paths
        }
    }
}
