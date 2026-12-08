# Changelog

## Unreleased

## 1.1.11 (2026-12-08)

- Release alongside dotenvx 3.0.0-rc9. No changes to loading.

## 1.1.10 (2026-12-08)

- `Options.Expand`, `DOTENV_EXPAND=false`, or Dotenv.toml `expand = false` turn off `${VAR}` expansion.

- BREAKING: `$(...)` command substitution is off by default. Enable it with `Options.Exec`, `DOTENV_EXEC=true`, or `exec = true` in Dotenv.toml.

- BREAKING: Loading is no longer always strict. Problems such as a missing file are printed to stderr and loading continues, matching the other SDKs. Add `LoadWith`, `OverloadWith`, and `ReadWith` with `Options{Strict, Exec, Expand}`; `Strict: true` restores the old errors.

- Treat command substitution output as text, escape command substitution with `\$(`, and use environment variables that are already set exactly as given.

## 1.1.9 (2026-12-06)

- Use `dotenvx sdk resolve` for delegated key resolution, with compatibility for older CLIs.

- Move the module to `github.com/dotenvx/dotenvx/dotenvx-go`. Update existing imports from `github.com/dotenvx/dotenvx-go`; the `dotenvx` package name and API remain unchanged.

## 1.1.7 (2026-12-03)

- Add built-in ML-KEM-768/AES-256-GCM envelope support through the shared primitives and SDK, including Base64 public keys and private seeds.

## 1.1.6 (2026-11-30)

- Document installation, file selection, and loading encrypted files.

## 1.1.5 (2026-11-30)

- Honor `DOTENV_FILE` and `DOTENV_PATH` when `Load`, `Overload`, and `Read` receive no file arguments. Exported private-key names can now select the matching files. Explicit file arguments retain precedence.
- Accept Classic private keys with v3 ciphertext and v3 private keys with Classic ciphertext.

## 1.1.4 (2026-11-23)

- Read configuration from `Dotenv.toml` or `dotenv.toml`. Projects using `Dotenvx.toml` or `dotenvx.toml` must rename the file.

## 1.1.3 (2026-11-22)

- Prefer `Dotenv.toml` and `dotenv.toml` for configuration, with the previous filenames still accepted as fallbacks.

## 1.1.2 (2026-11-22)

- Allow a matching private key in `.env.keys` to decrypt values even when the public key names another custody provider.

## 1.1.1 (2026-11-21)

- Support v3 public keys, private keys, and ciphertext, and match available private keys to their custody providers.

## 1.1.0 (2026-11-14)

- Add environment validation and secret storage policies through `Dotenvx.toml` or `dotenvx.toml`.

## 1.0.4 (2026-11-14)

- Update the bundled primitives to 4.4.4.

## 1.0.3 (2026-11-14)

- Update the bundled primitives to 4.4.3.

## 1.0.2 (2026-11-14)

- Support Armor server-side decryption through the dotenvx CLI.

## 1.0.1 (2026-11-13)

- Report the source of a private key in the load summary only when a value needs decryption.

## 1.0.0 (2026-11-13)

- Mark the Go module stable with the same `Load`, `Overload`, and `Read` API.

## 0.1.1 (2026-11-13)

- Publish the Go module with native libraries for macOS and glibc Linux on amd64 and arm64. Load or read plaintext and encrypted dotenv files.
