# Changelog

## Unreleased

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
