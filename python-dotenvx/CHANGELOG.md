# Changelog

## Unreleased

## 3.1.12 (2026-12-08)

- Release alongside dotenvx 3.0.0-rc9. No changes to loading.

## 3.1.11 (2026-12-08)

- Add an `expand` option (default on). `DOTENV_EXPAND=false` and Dotenv.toml `expand = false` also turn expansion off.

- BREAKING: `$(...)` command substitution is off by default. Pass `exec=True`, set `DOTENV_EXEC=true`, or add `exec = true` to Dotenv.toml.

- Treat command substitution output as text, escape command substitution with `\$(`, and use environment variables that are already set exactly as given.

## 3.1.10 (2026-12-06)

- Use `dotenvx sdk resolve` for delegated key resolution, with compatibility for older CLIs.

- Publish the Python package from the main dotenvx repository using Python-specific release tags.

## 3.1.8 (2026-12-03)

- Add built-in ML-KEM-768/AES-256-GCM envelope support through the shared primitives and SDK, including Base64 public keys and private seeds.

## 3.1.7 (2026-11-30)

- Document file selection, override behavior, and deployment with encrypted files.

## 3.1.6 (2026-11-25)

- Accept Classic private keys with v3 public keys and ciphertext, and v3 private keys with Classic ciphertext. Publish verified wheels through the public distribution.

## 3.1.5 (2026-11-23)

- **Breaking change.** The loader now discovers only `Dotenv.toml` and `dotenv.toml`. Rename any `Dotenvx.toml` or `dotenvx.toml` configuration.

## 3.1.4 (2026-11-22)

- Prefer `Dotenv.toml` and `dotenv.toml` for configuration and accept the previous filenames as fallbacks.

## 3.1.3 (2026-11-22)

- Look for private keys in both adjacent key files and the project’s `.env.keys`.

## 3.1.2 (2026-11-21)

- Support v3 public keys, private keys, and ciphertext. Improve matching of locally available private keys.

## 3.1.1 (2026-11-15)

- Redact configured secret values from standard output.

## 3.1.0 (2026-11-14)

- Add validation, storage, and redaction policies through the shared loader. This release reads `Dotenvx.toml` or `dotenvx.toml`.

## 3.0.10 (2026-11-14)

- Update the shared primitives to 4.4.4.

## 3.0.9 (2026-11-14)

- Update the shared primitives to 4.4.3.

## 3.0.8 (2026-11-14)

- Support Armor server-side decryption through a compatible dotenvx CLI. Update the shared primitives to 4.4.2.

## 3.0.7 (2026-11-14)

- Omit key-source diagnostics from the injection summary when the loader can preserve existing values without decrypting. Update the shared primitives to 4.4.1.

## 3.0.6 (2026-11-13)

- Improve the display of absolute paths in injection summaries and update the Quickstart.

## 3.0.5 (2026-11-13)

- Update the package description.

## 3.0.4 (2026-11-13)

- Add opt-in resolution of `op://` and `bw://` secret references with `resolve_references=True`.

## 3.0.2 (2026-11-13)

- Show `.env` as a relative path in the injection summary when it is in the working directory.

## 3.0.1 (2026-11-13)

- Honor `DOTENV_QUIET` when reporting injected variables.

## 3.0.0 (2026-11-13)

- Move loading and file selection to the shared Rust SDK. Support multiple paths, loading conventions, explicit key files, and strict diagnostics.
- **Breaking change.** `load_dotenv()` and `dotenv_values()` drop the `verbose`, `interpolate`, and `encoding` arguments. Use keyword arguments for options after the path. `find_dotenv()` drops `usecwd`.

## 2.0.1 (2026-09-11)

- Update the native loader to dotenvx-primitives 3.0.1.

## 2.0.0 (2026-07-29)

### Added

- Add `load_dotenv`, `dotenv_values`, and `find_dotenv` with the same public
  arguments and defaults as `python-dotenv`.
- Add native dotenv parsing, expansion, command substitution, and decryption
  through `dotenvx-primitives` 2.1.1.
- Add automatic decryption using `DOTENV_PRIVATE_KEY` environment variables
  or a neighboring `.env.keys` file.
- Add conformance tests against `python-dotenv` 1.2.2, plus dotenvx encrypted
  loading behavior.

### Changed

- Package the Rust implementation as a PyO3 native extension inside each
  Python wheel.
- Build and publish Linux, macOS, and Windows wheels using Maturin.
- Use Python ABI3 wheels compatible with CPython 3.8 and newer.
- Keep `load_dotenvx` as a backward-compatible API returning parsed values.

### Removed

- Remove the `dotenvx-postinstall` command and runtime dotenvx CLI download.
- Remove the external dotenvx executable dependency.
- Remove the legacy setuptools build configuration.

### Security

- Upgrade PyO3 to 0.29.0, resolving its known iterator out-of-bounds read,
  missing closure synchronization bound, and string conversion buffer-overflow
  advisories.

## [0.3.0](https://github.com/dotenvx/python-dotenvx/compare/v0.2.6...v0.3.0) (2025-05-02)

### Added

* Add `dotenv_path` and `override` arguments (#4)

## [0.2.6](https://github.com/dotenvx/python-dotenvx/compare/v0.2.5...v0.2.6) (2025-05-02)

### Changed

* Add force to the binary install

## [0.2.5](https://github.com/dotenvx/python-dotenvx/compare/v0.2.4...v0.2.5) (2025-05-01)

### Added

* Add additional bin/* candidate to check for dotenvx binary

## [0.2.4](https://github.com/dotenvx/python-dotenvx/compare/v0.2.3...v0.2.4) (2025-05-01)

### Added

* Add the ability to specify the `os` and `arch` on `dotenvx-postinstall`

## [0.2.3](https://github.com/dotenvx/python-dotenvx/compare/v0.2.2...v0.2.3) (2025-05-01)

### Changed

* Patch `dotenvx` binary install across multiple edge cases

## [0.2.2](https://github.com/dotenvx/python-dotenvx/compare/v0.2.1...v0.2.2) (2025-05-01)

### Changed

* Adjust installation of `dotenvx` binary on demand

## [0.2.1](https://github.com/dotenvx/python-dotenvx/tree/v0.2.1) (2025-05-01)

### Added

* Install the `dotenvx` binary on install of the python package

## 0.2.0 (2024-10-18)

- Mark the package as a work in progress and direct users to the CLI.

## 0.1.2 (2024-10-18)

- Correct the package license metadata.

## 0.1.1 (2024-10-18)

- Update the README.

## 0.1.0 (2024-10-18)

- Raise `NotImplementedError` from the placeholder loader and point to the CLI instructions.

## 0.0.2 (2024-10-18)

- Update the package description.

## 0.0.1 (2024-10-18)

- Publish the initial Python package with a placeholder `load_dotenvx()` function.
