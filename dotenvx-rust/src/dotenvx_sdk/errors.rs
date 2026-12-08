pub const MISSING_REQUIRED_ARGUMENT: &str = "MISSING_REQUIRED_ARGUMENT";

/// Format coded errors once, with the same fix guidance as Node dotenvx.
pub fn format_error(code: &str, message: &str) -> String {
    let prefix = format!("[{code}] ");
    let message = message.strip_prefix(&prefix).unwrap_or(message);
    let message = format!("{prefix}{message}");
    match help(code) {
        Some(help) if !message.contains(". fix: [") => format!("{message}. fix: [{help}]"),
        _ => message,
    }
}

// Carried over from dotenvx/src/lib/helpers/errors.js (ISSUE_BY_CODE).
fn help(code: &str) -> Option<&'static str> {
    match code {
        "PLAINTEXT_ENV" => Some("https://github.com/dotenvx/dotenvx/issues/1060"),
        "COMMAND_EXITED_WITH_CODE" => Some("https://github.com/dotenvx/dotenvx/issues/new"),
        "COMMAND_SUBSTITUTION_FAILED" => Some("https://github.com/dotenvx/dotenvx/issues/532"),
        #[cfg(feature = "exec")]
        "EXEC_DISABLED" => Some("add exec = true to Dotenv.toml or pass --exec"),
        #[cfg(not(feature = "exec"))]
        "EXEC_DISABLED" => Some("use a dotenvx build that includes exec"),
        "DECRYPTION_FAILED" => Some("https://github.com/dotenvx/dotenvx/issues/757"),
        "INVALID_COLOR" => Some("must be 256 colors"),
        "INVALID_CONVENTION" => Some("https://github.com/dotenvx/dotenvx/issues/761"),
        "INVALID_PRIVATE_KEY" => Some("https://github.com/dotenvx/dotenvx/issues/465"),
        "INVALID_PUBLIC_KEY" => Some("https://github.com/dotenvx/dotenvx/issues/756"),
        "1PASSWORD_FAILED" => Some("https://www.1password.dev/cli/get-started"),
        "BITWARDEN_FAILED" => Some("https://bitwarden.com/help/cli/"),
        "MALFORMED_DOTENV_TOML" => Some("https://github.com/dotenvx/dotenvx/issues/1040"),
        "MALFORMED_ENCRYPTED_DATA" => Some("https://github.com/dotenvx/dotenvx/issues/467"),
        "MISPAIRED_PRIVATE_KEY" => Some("https://github.com/dotenvx/dotenvx/issues/752"),
        "MISSING_DIRECTORY" => Some("https://github.com/dotenvx/dotenvx/issues/758"),
        "MISSING_ENV_FILE" => Some("https://github.com/dotenvx/dotenvx/issues/484"),
        "MISSING_ENV_KEYS_FILE" => Some("https://github.com/dotenvx/dotenvx/issues/775"),
        "MISSING_ENV_FILES" => Some("https://github.com/dotenvx/dotenvx/issues/760"),
        "MISSING_KEY" => Some("https://github.com/dotenvx/dotenvx/issues/759"),
        "MISSING_LOG_LEVEL" => Some("must be valid log level"),
        "MISSING_PRIVATE_KEY" => Some("https://github.com/dotenvx/dotenvx/issues/464"),
        "MISSING_PUBLIC_KEY" => Some("https://github.com/dotenvx/dotenvx/issues/865"),
        "MISSING_VALUE" => Some("https://github.com/dotenvx/dotenvx/issues/864"),
        "FILE_NOT_WRITABLE" => Some("https://github.com/dotenvx/dotenvx/issues/890"),
        "WRONG_PRIVATE_KEY" => Some("https://github.com/dotenvx/dotenvx/issues/466"),
        _ => None,
    }
}
