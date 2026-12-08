# Changelog

## Unreleased

## 5.0.10 (2026-12-08)

- Release alongside dotenvx 3.0.0-rc9. No changes to loading.

## 5.0.9 (2026-12-08)

- Add `exec` and `expand` Cargo features (both default). Without `exec`, nothing can run commands and `evaluate` is not compiled. Without `expand`, `${VAR}` loads as text. Add `ParseOptions.expand` and `expand_keys` (on by default), and Dotenv.toml `expand` at the root and per key.

- Accept a root `telemetry` setting in Dotenv.toml, read with `dotenvtoml_telemetry`.

- BREAKING: `$(...)` command substitution is off by default. Set `ParseOptions.exec` (or per key with `exec_keys`) to run it. Otherwise values load as text and `parse` reports `EXEC_DISABLED`. Dotenv.toml accepts `exec = true` at the root and per key.

- Run each `$(...)` once and keep its output as text, as shells do. Nested substitutions such as `$(echo $(whoami))` still work.

- `\$(` now escapes command substitution: the text stays literal as `$(...)` and the command does not run.

- Use values that already exist in the environment exactly as given. `parse` no longer expands or runs `$(...)` in them, including encrypted ones after decryption.

## 5.0.8 (2026-12-06)

- Show `.env.keys` and platform-specific OS store names in custody summaries.

## 5.0.6 (2026-12-03)

- Add built-in ML-KEM-768/AES-256-GCM envelope support through the shared primitives and SDK, including Base64 public keys and private seeds.

## 5.0.5 (2026-11-30)

- Include the README and changelog in the published crate.
- Accept equivalent Classic and v3 private-key representations when decrypting. Add helpers to convert public keys and ciphertext envelopes between formats without decrypting the payload.

## 5.0.4 (2026-11-23)

- Rename `parsedotenvxfile` to `parsedotenvtoml`. Invalid policy input now reports `MALFORMED_DOTENV_TOML`.

## 5.0.3 (2026-11-22)

- Use the `Dotenv.toml` filename in policy diagnostics and documentation.

## 5.0.2 (2026-11-22)

- Allow a matching private key from a local key file to decrypt values even when their public key names another custody provider. Environment keys take precedence.

## 5.0.1 (2026-11-21)

- Generate v3 keypairs and support versioned ciphertext alongside the Classic format. Recognize custody metadata attached to v3 public keys.

## 5.0.0 (2026-11-14)

- Replace the Dotenvxfile policy syntax with TOML. Migrate validation, storage, and profile rules to TOML before upgrading from 4.x.

## 4.4.4 (2026-11-14)

- Add `parse_decrypted_source` for parsing values decrypted by Armor while preserving the original source's assignment order.
- Expose `decrypted_replacements` to validate an Armor response and map the original ciphertexts to literal plaintext values.
- Omit the custody annotation in injection summaries when the caller supplies no custody labels.

For releases through 4.4.0, see the [crate's version history](https://crates.io/crates/dotenvx-primitives/versions).
