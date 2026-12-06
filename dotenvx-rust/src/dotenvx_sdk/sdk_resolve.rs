use crate::dotenvx_sdk::{CustodyError, CustodyKey, CustodyResolution, LoadOptions};
use serde::Deserialize;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

#[derive(Deserialize)]
struct Key {
    public_key: String,
    private_key: Option<String>,
    custody: Option<String>,
    src: Option<String>,
}

#[derive(Deserialize)]
struct Failure {
    error: Error,
}

#[derive(Deserialize)]
struct Error {
    code: String,
    message: String,
}

pub fn lookup(
    options: &LoadOptions,
    filename: Option<&str>,
    public: &str,
    source: &str,
) -> Result<Option<CustodyResolution<String>>, CustodyError<String>> {
    let Some(binary) = executable(options) else {
        return Ok(None);
    };
    for operation in ["resolve", "keyring"] {
        let mut command = Command::new(&binary);
        command
            .current_dir(&options.cwd)
            .env_clear()
            .envs(&options.process_env)
            .args(["sdk", operation]);
        let file = Path::new(filename.unwrap_or(".env"));
        path_arg(&mut command, "--file=", file);
        if let Some(paths) = &options.key_files {
            if paths.is_empty() {
                command.arg("--keys-file=");
            }
            for path in paths {
                path_arg(&mut command, "--keys-file=", path);
            }
        } else if options.adjacent_keys && filename.is_some() {
            let mut adjacent = file.as_os_str().to_owned();
            adjacent.push(".keys");
            path_arg(&mut command, "--keys-file=", Path::new(&adjacent));
            path_arg(
                &mut command,
                "--keys-file=",
                &file.with_file_name(".env.keys"),
            );
        }
        command
            .env("DOTENVX_SDK_SOURCE_STDIN", "1")
            .args(["--", public]);
        let Some((status, output)) = crate::dotenvx_sdk::subprocess::capture_interactive(
            command,
            source.as_bytes().to_vec(),
            Duration::from_secs(660),
            crate::dotenvx_sdk::CUSTODY_SOURCE_LIMIT,
        ) else {
            return Ok(None);
        };
        if status.code() == Some(2) && operation == "resolve" {
            continue;
        }
        if status.code() == Some(1) {
            if let Ok(failure) = serde_json::from_str::<Failure>(&output) {
                return Err(CustodyError {
                    code: failure.error.code,
                    message: failure.error.message,
                });
            }
        }
        if status.success() {
            if let Ok(key) = serde_json::from_str::<Key>(&output) {
                if key.public_key == public {
                    if let Some(src) = key.src {
                        return Ok(Some(CustodyResolution::DecryptedSource(src)));
                    }
                    return Ok(key
                        .private_key
                        .zip(key.custody)
                        .map(|(private_key, custody)| {
                            CustodyResolution::Key(CustodyKey {
                                private_key,
                                custody,
                            })
                        }));
                }
            }
        }
        // Older CLI builds and binaries without sdk cannot handle this request.
        return Ok(None);
    }
    Ok(None)
}

fn path_arg(command: &mut Command, option: &str, path: &Path) {
    let mut arg = OsString::from(option);
    arg.push(path);
    command.arg(arg);
}

fn executable(options: &LoadOptions) -> Option<PathBuf> {
    if let Some(binary) = &options.custody_cli {
        return Some(binary.clone());
    }
    #[cfg(windows)]
    let path = options
        .process_env
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("PATH"))
        .map(|(_, value)| value)?;
    #[cfg(not(windows))]
    let path = options.process_env.get("PATH")?;

    // Resolve against the caller's PATH before switching to the project's directory.
    let name = format!("dotenvx{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(OsStr::new(path))
        .filter(|directory| !directory.as_os_str().is_empty())
        .filter_map(|directory| std::path::absolute(directory.join(&name)).ok())
        .find(|candidate| {
            let Ok(metadata) = candidate.metadata() else {
                return false;
            };
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if metadata.permissions().mode() & 0o111 == 0 {
                    return false;
                }
            }
            metadata.is_file()
        })
}
