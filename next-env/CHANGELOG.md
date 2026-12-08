# Changelog

Release notes for the 3.x line of `@dotenvx/next-env`.

## Unreleased

## 3.1.11 (2026-12-08)

- Release alongside dotenvx 3.0.0-rc9. No changes to loading.

## 3.1.10 (2026-12-08)

- BREAKING: `$(...)` command substitution is off by default. Set `DOTENV_EXEC=true` or add `exec = true` to Dotenv.toml (root or per key). `DOTENV_EXPAND=false` or Dotenv.toml `expand = false` turn off `${VAR}` expansion.

- Treat command substitution output as text, escape command substitution with `\$(`, and use environment variables that are already set exactly as given.

## 3.1.9 (2026-12-06)

- Use `dotenvx sdk resolve` for delegated key resolution, with compatibility for older CLIs.

## 3.1.7 (2026-12-03)

- Add built-in ML-KEM-768/AES-256-GCM envelope support through the shared primitives and SDK, including Base64 public keys and private seeds.

## 3.1.6 (2026-11-30)

- Accept Classic private keys with v3 ciphertext and v3 private keys with Classic ciphertext.
- Document the Next.js override, file precedence and server-side usage. Include these release notes in the npm package.

## 3.1.5 (2026-11-23)

- Use `Dotenv.toml` or `dotenv.toml` for policy. Rename any older `Dotenvx.toml` or `dotenvx.toml` files when upgrading.

## 3.1.4 (2026-11-22)

- Prefer `Dotenv.toml` and `dotenv.toml` for policy. The older filenames are still accepted in this version.

## 3.1.3 (2026-11-22)

- Use a matching local private key from `.env.keys` even when the public-key header names a remote custodian.

## 3.1.2 (2026-11-21)

- Make release retries reuse identical native bundles across gzip implementations and file-permission differences.

## 3.1.1 (2026-11-21)

- Support the v3 public-key, private-key and ciphertext formats through the shared loader.
- Link the npm package to the public `dotenvx/next-env` distribution and the Next.js setup guide.

## 3.1.0 (2026-11-14)

- Add TOML configuration for environment validation, storage rules and redaction. This release used the filenames `Dotenvx.toml` and `dotenvx.toml`.

## 3.0.7 (2026-11-14)

- Update the shared dotenv parser and decryption library to 4.4.4.

## 3.0.6 (2026-11-14)

- Update the shared dotenv parser and decryption library to 4.4.3.

## 3.0.5 (2026-11-14)

- Support Armor server-side decryption through a compatible standalone CLI.

## 3.0.4 (2026-11-13)

- Report key custody in the injection summary only when a value needs decryption.

## 3.0.3 (2026-11-13)

- Embed the native addons in the JavaScript bundle so bundled applications can load the addon when a separate binary is unavailable.

## 3.0.2 (2026-11-13)

- Clarify how to install the standalone CLI alongside the Next.js npm package.

## 3.0.1 (2026-11-13)

- Document the npm override, example server route and encrypted deployment workflow.

## 3.0.0 (2026-11-13)

- Ship a Rust-backed replacement for `@next/env`. It loads and decrypts env files in Next.js order, including at server-module startup, and supports local private keys and CLI-delegated key lookup.
