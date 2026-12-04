use crate::dotenvx_sdk::{CustodyError, LoadOptions};
#[cfg(any(feature = "1password", feature = "bitwarden"))]
use std::{process::Command, time::Duration};

pub(super) fn resolve(
    options: &LoadOptions,
    _key: &str,
    value: &str,
) -> Result<Option<String>, CustodyError<String>> {
    if !options.resolve_references {
        return Ok(None);
    }
    if value.starts_with("op://")
        && !options.no_1password
        && options
            .process_env
            .get("DOTENVX_NO_1PASSWORD")
            .is_none_or(|value| value != "true")
    {
        #[cfg(feature = "1password")]
        return resolve_onepassword(value)
            .map(Some)
            .map_err(|message| failure("1PASSWORD_FAILED", message, _key));
        #[cfg(not(feature = "1password"))]
        return Err(missing("1password", "op://"));
    }
    if let Some(_reference) = value.strip_prefix("bw://") {
        if !options.no_bitwarden
            && options
                .process_env
                .get("DOTENVX_NO_BITWARDEN")
                .is_none_or(|value| value != "true")
        {
            #[cfg(feature = "bitwarden")]
            {
                let session = options
                    .process_env
                    .get("BW_SESSION")
                    .filter(|value| !value.is_empty());
                return resolve_bitwarden(_reference, session.map(String::as_str))
                    .map(Some)
                    .map_err(|message| failure("BITWARDEN_FAILED", message, _key));
            }
            #[cfg(not(feature = "bitwarden"))]
            return Err(missing("bitwarden", "bw://"));
        }
    }
    Ok(None)
}

#[cfg(not(all(feature = "1password", feature = "bitwarden")))]
fn missing(provider: &str, scheme: &str) -> CustodyError<String> {
    CustodyError {
        code: "INSTALL_PLEASE".into(),
        message: format!("dotenvx {provider} is not installed to use {scheme}"),
    }
}

#[cfg(any(feature = "1password", feature = "bitwarden"))]
fn failure(code: &str, message: &str, key: &str) -> CustodyError<String> {
    CustodyError {
        code: code.into(),
        message: format!("{message} for {key}"),
    }
}

#[cfg(feature = "1password")]
fn resolve_onepassword(reference: &str) -> Result<String, &'static str> {
    let mut command = Command::new("op");
    command.args(["read", reference, "--no-newline"]);
    read(command).ok_or("1Password CLI could not resolve the secret reference")
}

#[cfg(feature = "bitwarden")]
fn resolve_bitwarden(reference: &str, session: Option<&str>) -> Result<String, &'static str> {
    let (item, field) = reference
        .rsplit_once('/')
        .filter(|(item, field)| !item.is_empty() && !field.is_empty())
        .ok_or("invalid Bitwarden Password Manager reference")?;
    if !matches!(field, "username" | "password" | "uri") {
        return Err("unsupported Bitwarden Password Manager field");
    }
    let session = session.ok_or("Bitwarden Password Manager requires an unlocked BW_SESSION")?;
    let mut command = Command::new("bw");
    command
        .args(["get", field, "--nointeraction", "--", item])
        .env("BW_SESSION", session);
    let output = read(command).ok_or("Bitwarden CLI could not resolve the secret reference")?;
    Ok(match output.strip_suffix('\n') {
        Some(line) => line.strip_suffix('\r').unwrap_or(line).to_owned(),
        None => output,
    })
}

#[cfg(any(feature = "1password", feature = "bitwarden"))]
fn read(command: Command) -> Option<String> {
    let (status, output) = crate::dotenvx_sdk::subprocess::capture_raw(
        command,
        Duration::from_secs(120),
        1024 * 1024,
    )?;
    (status.success() && !output.contains('\0')).then_some(output)
}
