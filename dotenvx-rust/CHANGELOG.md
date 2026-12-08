# Changelog

## Unreleased

## 1.1.10 (2026-12-08)

- Release alongside dotenvx 3.0.0-rc9. No changes to loading.

## 1.1.9 (2026-12-08)

- `Options::expand`, `DOTENV_EXPAND=false`, or Dotenv.toml `expand = false` turn off `${VAR}` expansion.

- BREAKING: `$(...)` command substitution is off by default. Enable it with `Options::exec`, `DOTENV_EXEC=true`, or `exec = true` in Dotenv.toml.

- BREAKING: `load()` is no longer always strict. Problems such as a missing file are printed to stderr and loading continues, matching the other SDKs. Add `load_with(Options { strict, exec, expand })`; `strict: true` restores the old errors.

- Treat command substitution output as text, escape command substitution with `\$(`, and use environment variables that are already set exactly as given.

## 1.1.8 (2026-12-06)

- Use `dotenvx sdk resolve` for delegated key resolution, with compatibility for older CLIs.

## 1.1.6 (2026-12-03)

- Add built-in ML-KEM-768/AES-256-GCM envelope support through the shared primitives and SDK, including Base64 public keys and private seeds.

## 1.1.5 (2026-11-30)

- Update to dotenvx-primitives 5.0.5 and accept matching Classic and v3 key representations during decryption.
- Document installation, file selection, and loading encrypted files.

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

- Support Armor server-side decryption through the dotenvx CLI. Report key custody in the load summary only when a value needs decryption.

## 1.0.0 (2026-11-13)

- Mark the crate stable and add repository metadata.

## 0.1.2 (2026-11-13)

- Fix the release workflow that stages and verifies the crate for publication.

## 0.1.0 (2026-11-13)

- Publish `dotenvx-official` with `load()` for reading plaintext and encrypted dotenv files into a map.
