use crate::dotenvx_sdk::{format_error, LoadOptions, Source};
use std::path::{Path, PathBuf};

pub struct Selection {
    pub sources: Vec<Source>,
    pub optional: bool,
}

/// Discovery is shared; adapters supply only their working directory and inputs.
pub fn find_file(cwd: &Path, filename: &str) -> Option<PathBuf> {
    cwd.ancestors()
        .map(|dir| dir.join(filename))
        .find(|path| path.is_file())
}

pub fn resolve(options: &LoadOptions) -> Result<Selection, String> {
    // Hosts with their own discovery rules supply an exact list of loaded files.
    if !options.implicit_files
        && options
            .sources
            .iter()
            .all(|source| matches!(source, Source::Named { .. }))
    {
        return Ok(Selection {
            sources: options.sources.clone(),
            optional: false,
        });
    }
    let env = &options.process_env;
    let convention = options.convention.as_deref().or_else(|| {
        ["DOTENV_CONVENTION", "DOTENV_CONFIG_CONVENTION"]
            .iter()
            .find_map(|name| env.get(*name).filter(|s| !s.is_empty()).map(String::as_str))
    });
    let environment = options
        .environment_name
        .as_deref()
        .or_else(|| {
            ["DOTENV_ENV", "NODE_ENV"]
                .iter()
                .find_map(|name| env.get(*name).filter(|s| !s.is_empty()).map(String::as_str))
        })
        .unwrap_or("development");
    let defaults = match convention {
        None => Vec::new(),
        Some("flow") => vec![
            format!(".env.{environment}.local"),
            format!(".env.{environment}"),
            ".env.local".into(),
            ".env".into(),
            ".env.defaults".into(),
        ],
        Some(name @ ("nextjs" | "rails")) => {
            let canonical =
                name == "rails" || ["development", "test", "production"].contains(&environment);
            let mut files = Vec::new();
            if canonical {
                files.push(format!(".env.{environment}.local"));
            }
            if environment != "test" {
                files.push(".env.local".into());
            }
            if canonical {
                files.push(format!(".env.{environment}"));
            }
            files.push(".env".into());
            files
        }
        Some(name) => {
            return Err(format_error(
                "INVALID_CONVENTION",
                &format!("invalid convention ({name})"),
            ))
        }
    };
    let mut sources = Vec::new();
    let has_file = options.sources.iter().any(|s| matches!(s, Source::File(_)));
    if !has_file && options.implicit_files {
        if let Some(value) = ["DOTENV_FILE", "DOTENV_PATH"]
            .iter()
            .find_map(|name| env.get(*name).filter(|s| !s.is_empty()))
        {
            sources.extend(files(value));
        }
        if sources.is_empty() && convention.is_none() {
            let mut names: Vec<_> = env
                .keys()
                .filter(|name| {
                    name.as_str() == "DOTENV_PRIVATE_KEY" || name.starts_with("DOTENV_PRIVATE_KEY_")
                })
                .collect();
            names.sort();
            for name in names {
                sources.push(Source::File(
                    match name.strip_prefix("DOTENV_PRIVATE_KEY_") {
                        Some(suffix) => format!(".env.{}", suffix.replace('_', ".").to_lowercase()),
                        None => ".env".into(),
                    },
                ));
            }
            if sources.is_empty() {
                let path = if options.search_upwards {
                    find_file(&options.cwd, ".env")
                        .filter(|path| path.parent() != Some(options.cwd.as_path()))
                } else {
                    None
                };
                sources.push(Source::File(
                    path.map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_else(|| ".env".into()),
                ));
            }
        }
    }
    for source in &options.sources {
        match source {
            Source::File(value) => sources.extend(files(value)),
            Source::Inline(_) | Source::Named { .. } => sources.push(source.clone()),
        }
    }
    let mut resolved = Vec::new();
    let mut has_directory = false;
    for source in sources {
        match source {
            Source::File(path) if options.cwd.join(&path).is_dir() => {
                has_directory = true;
                let names = if convention.is_some() {
                    defaults.clone()
                } else {
                    vec![".env".into()]
                };
                resolved.extend(names.into_iter().map(|name| {
                    Source::File(Path::new(&path).join(name).to_string_lossy().into_owned())
                }));
            }
            source => resolved.push(source),
        }
    }
    if convention.is_some() && !has_directory {
        let mut files: Vec<_> = defaults.into_iter().map(Source::File).collect();
        files.extend(resolved);
        resolved = files;
    }
    Ok(Selection {
        sources: resolved,
        optional: convention.is_some(),
    })
}

fn files(value: &str) -> impl Iterator<Item = Source> + '_ {
    value
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| Source::File(s.into()))
}
