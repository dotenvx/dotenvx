# Changelog

All notable changes to this project will be documented in this file. See [standard-version](https://github.com/conventional-changelog/standard-version) for commit guidelines.

## Unreleased

## 5.1.18 (2026-12-08)

- Release alongside dotenvx 3.0.0-rc9. No changes to loading.

## 5.1.17 (2026-12-08)

- Add an `expand:` option (default on). `DOTENV_EXPAND=false` and Dotenv.toml `expand = false` also turn expansion off.

- BREAKING: `$(...)` command substitution is off by default. Pass `exec: true`, set `DOTENV_EXEC=true`, or add `exec = true` to Dotenv.toml.

- Treat command substitution output as text, escape command substitution with `\$(`, and use environment variables that are already set exactly as given.

## 5.1.16 (2026-12-06)

- Use `dotenvx sdk resolve` for delegated key resolution, with compatibility for older CLIs.

## 5.1.15 (2026-12-04)

- Publish the Ruby and Rails gems from the main dotenvx repository using Ruby-specific release tags.

## 5.1.14 (2026-12-03)

- Expose `Dotenvx::Primitives` for key generation, derivation, encryption, decryption, and algorithm detection using the shared Rust implementation.

## 5.1.13 (2026-12-03)

- Add built-in ML-KEM-768/AES-256-GCM envelope support through the shared primitives and SDK, including Base64 public keys and private seeds.

## 5.1.12 (2026-12-02)

- Set a valid Mach-O install name in the macOS native gem so it loads on macOS versions that reject an empty name.

## 5.1.11 (2026-12-01)

- Build and test both Linux gems on Ubuntu 22.04 so they load on systems with glibc 2.35, including Heroku-22.

## 5.1.10 (2026-11-30)

- Add the example `.env` file and run command to the Ruby quickstart, and show how to supply its private key in production.

## 5.1.9 (2026-11-30)

- **Behavior change:** Remove automatic Rails env-file layering. Rails now uses the shared SDK defaults: `DOTENV_FILE` / `DOTENV_PATH`, exported private-key file inference, then `.env`. Set `DOTENV_CONVENTION=rails` to opt back into Rails layering.
- Honor file-selection environment variables relative to the Rails app root, without changing the process working directory.

## 5.1.8 (2026-11-30)

- Point the `dotenvx` and `dotenvx-rails` gem homepages to the GitHub README.
- Add a Rails Quickstart with Gemfile setup and automatic env loading.
- Document the 5.x release history.

## 5.1.7 (2026-11-24)

- Accept Classic private keys with v3 public keys and ciphertext, and v3 private keys with Classic ciphertext.
- Publish the tested native and Rails gems through the generated public distribution, with artifact identity and checksum verification.

## 5.1.6 (2026-11-23)

- **Breaking:** Discover configuration only as `Dotenv.toml` or `dotenv.toml`; remove the older `Dotenvx.toml` and `dotenvx.toml` fallbacks.
- Update the shared primitives to 5.0.4.

## 5.1.5 (2026-11-22)

- Prefer `Dotenv.toml` and `dotenv.toml` for configuration, while retaining the previous filenames as fallbacks in this release.
- Update the shared primitives to 5.0.3.

## 5.1.4 (2026-11-22)

- Look up private keys in both adjacent key files and the project's `.env.keys` file.
- Update the shared primitives to 5.0.2.

## 5.1.3 (2026-11-21)

- Support the v3 public-key, private-key, and ciphertext formats.
- Improve custody handling and matching of locally available private keys.
- Update the shared primitives to 5.0.1.

## 5.1.2 (2026-11-15)

- Fix native output-redaction array handling across Ruby versions.

## 5.1.1 (2026-11-15)

- Redact configured secret values in Ruby output using the shared policy engine.

## 5.1.0 (2026-11-14)

- Add TOML configuration for validation, storage policy, and redaction through the shared loader. This release used `Dotenvx.toml` and `dotenvx.toml`.
- Update the shared primitives to 5.0.0.

## 5.0.10 (2026-11-14)

- Update the shared primitives to 4.4.4.

## 5.0.9 (2026-11-14)

- Update the shared primitives to 4.4.3.

## 5.0.8 (2026-11-14)

- Support Armor server-side decryption through the CLI-delegated custody path.
- Update the shared primitives to 4.4.2.

## 5.0.7 (2026-11-13)

- Improve injected-variable summaries.
- Update the shared primitives to 4.4.1.

## 5.0.6 (2026-11-13)

- Improve absolute-path handling in file selection.
- Refresh the Ruby Quickstart and usage documentation.

## 5.0.5 (2026-11-13)

- Refresh the gem description.

## 5.0.4 (2026-11-13)

- Rebuild the gems under a new release version; no additional Ruby source changes.

## 5.0.3 (2026-11-13)

- Add opt-in `op://` and `bw://` secret-reference resolution through the shared SDK.
- Build against the shared primitives.

## 5.0.2 (2026-11-12)

- Honor `DOTENV_QUIET` when reporting injected variables.

## 5.0.1 (2026-11-12)

- Correct the RubyGems homepage and source repository metadata.

## 5.0.0 (2026-11-12)

- Move Ruby loading onto the shared `dotenvx-sdk` Rust engine, including common file selection, decryption, conventions, key files, and diagnostics.
- Preserve the Ruby `Dotenvx.load`, `parse`, overwrite, and strict-loading APIs and the `dotenvx-rails` integration.
- Version the native gem and Rails integration together.

## 4.0.5

- Continue after parse and decryption errors by default, with strict and
  error-code ignore options for callers that need them.

## 4.0.4

- Report the unique variables injected from readable dotenv files.

## 4.0.0

- Load plaintext and encrypted dotenv files through `dotenvx-primitives`.
- Bundle the Rust implementation as a Magnus native extension.
- Match the conventional Ruby dotenv loading, parsing, overwrite, and strict
  missing-file APIs.
- Publish native `dotenvx` gems for Linux, macOS, and Windows from one tag.

## 0.1.0 and prior

Please see commit history.
