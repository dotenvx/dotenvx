# dotenvx-primitives

Official Rust implementation of
[`@dotenvx/primitives`](https://github.com/dotenvx/primitives).

It provides dotenv parsing, expansion, command evaluation, secp256k1 ECIES
encryption and decryption, keyrings, scanning, matching, sealed detection, and
dotenv source updates, Dotenv.toml policies, profile selection, validation, and redaction.

[Changelog](CHANGELOG.md) · [Published crate files](https://docs.rs/crate/dotenvx-primitives/latest/source/)

## Quickstart

Add the crate to a Rust application.

```sh
cargo add dotenvx-primitives@5
```

Parse a dotenv string and read one value. The caller supplies the source and
decides what to do with the result.

```rust
// src/main.rs
use dotenvx_primitives::{parse, ParseOptions};

fn main() {
    let result = parse("HELLO=World", &ParseOptions::default());
    assert!(result.errors.is_empty());
    println!("Hello {}", result.parsed["HELLO"]);
}
```

```sh
cargo run --quiet
# Hello World
```

To parse a file, read it with `std::fs::read_to_string` and pass its contents to
`parse`. For a Rust application that wants to discover files and read the
resolved environment as a map, use the `dotenvx-official` crate.

## API

The crate mirrors the Node primitives with typed Rust inputs and results.
Rust `parse`, `parsearrays`, and `keyring` are synchronous, corresponding to
Node’s `parseSync`, `parsearraysSync`, and `keyringSync`; there are no separate
async exports or provider callbacks in this crate.

One Dotenv.toml source produces two policies for different stages:

| Generate | Validate | Rules per key | Values supplied to the checker |
| --- | --- | --- | --- |
| `policy` | `check` | `env` and `stdout` | Final resolved environment strings |
| `storagepolicy` | `storagecheck` | `storage` only | Original stored strings, before decryption |

Both policy generators work in memory. The caller supplies the source text and
values; these primitives do not read files or load the shell environment.

| Rust | Purpose |
| --- | --- |
| `check` | Check a compiled Dotenv.toml policy against final environment values |
| `decrypt` | Decrypt an encrypted dotenvx value |
| `derive` | Derive a compressed public key from a private key |
| `encrypt` | Encrypt a value for a public key |
| `encrypted` | Recognize Classic and v3 ciphertext prefixes |
| `evaluate` | Evaluate `$(command)` substitutions |
| `expand` | Expand environment-variable expressions |
| `injectsummary` | Format an injection summary from counts and source filenames |
| `keypair` | Generate or restore a secp256k1 keypair |
| `keyring` | Build a public-to-private-key map |
| `r#match` | Create a key-pattern matcher |
| `parse` | Parse, expand, decrypt, and classify dotenv strings |
| `parsearrays` | Parse dotenv values while preserving duplicate assignments |
| `parsedotenvtoml` | Return declared keys with empty string values from Dotenv.toml source |
| `policy` | Compile Dotenv.toml text into a resolved policy |
| `profile` | Select a comma-separated file list from profiles and caller inputs |
| `publickeys` | Extract dotenv public-key metadata |
| `redact` | Replace literal secret strings with redacted markers |
| `remove` | Remove dotenv assignments by key |
| `scan` | Scan dotenv assignments, duplicates, and comments |
| `sealed` | Check whether values are encrypted, blank, or secret references |
| `storagecheck` | Validate original stored strings against a storage policy |
| `storagepolicy` | Compile storage rules from Dotenv.toml source for one file |
| `upsert` | Insert or replace dotenv assignments |

`match` is a Rust keyword, so its public function is called with the raw
identifier `r#match`.

### `injectsummary`

`injectsummary(count: usize, files: &[&str]) -> String`
returns the same injection summary as the JavaScript primitive. Rust callers
supply both arguments; use `&[]` when no files are supplied. The function
does not log or inspect environment values. Callers control output, colors,
and quiet settings.

```rust
use dotenvx_primitives::injectsummary;

assert_eq!(injectsummary(2, &[".env"]), "⟐ injected env (2) from .env");
```

### `check`

Validates final string values against a compiled `Policy`, returning a
`CheckResult { checked, errors }`. Inputs remain unchanged. Values are visible by default. Set root `redacted = true` or per-key
`redacted = true` to hide declared values. Secrets embedded in a public value are
still masked. Diagnostics contain `key`, `code`, `rule`, `message`, and `strict`.
Strictness is reported for the caller to enforce.

```rust
use dotenvx_primitives::{check, policy};
use std::collections::HashMap;

let rules = policy("redacted = true\n[env.TOKEN]", None)?;
let env = HashMap::from([("TOKEN".into(), "abc123".into())]);
let result = check(&rules, &env);
assert_eq!(result.checked["TOKEN"], "[REDACTED]");
assert!(result.errors.is_empty());
```

### `parsedotenvtoml`

`parsedotenvtoml(source, file)` returns declared keys with empty string values
as an `IndexMap<String, String>`. `None` selects `.env`.

```rust
use dotenvx_primitives::parsedotenvtoml;

let parsed = parsedotenvtoml("[env.PORT]\n[env.TOKEN]", None)?;
assert_eq!(parsed["PORT"], "");
assert_eq!(parsed["TOKEN"], "");
```

### `policy`

`policy(source, file)` compiles Dotenv.toml text in memory. `None` selects `.env`;
`Some("")` selects no file blocks. A comma-separated selection applies files
from lowest to highest precedence, with the first file winning. Only explicit
attributes override prior declarations. All declarations, including inactive
blocks and profiles, are validated. Malformed input returns `MALFORMED_DOTENV_TOML`.
Syntax errors include `Error.location` with start/end line, column, and offset
positions. No files, environment variables, or commands are read or executed.

```rust
use dotenvx_primitives::{policy, ValueType};

let rules = policy(r#"
strict = true

[env.TOKEN]

[env.PORT]
type = "port"
redacted = false

[files.".env.production".env.TOKEN]
min = 20
"#, Some(".env.production,.env"))?;
assert_eq!(rules.keys["PORT"].env.r#type, ValueType::Port);
assert_eq!(rules.keys["TOKEN"].env.min.as_deref(), Some("20"));
```

`Policy.keys` preserves declaration order using `IndexMap`. Each `KeyPolicy`
contains `env` and `stdout`, matching Node’s result structure. `ValueRules`
contains `r#type: ValueType`, optional decimal-string `min` and `max`, optional
`r#enum: Vec<String>`, and boolean `required` and `strict`. `StdoutPolicy` contains
`redacted: bool`.

Supported types are `string`, `integer`, `boolean`, `port`, `url`, `email`, and
`ip`. Integer comparisons use arbitrary precision; string bounds count Unicode
code points. Ports default to bounds 0–65535. Keys are optional by default.
A root `telemetry = false` opts the project out of anonymous CLI telemetry;
read it with `dotenvtoml_telemetry(source)`. Use `storage = "encrypted"` to require ciphertext and `redacted = true` to mask
a value in output. Duplicate declarations and options are errors.
Rust types replace JavaScript’s runtime argument-type checks.

### `storagepolicy`

`storagepolicy(source, file)` compiles storage rules for exactly one filename
(`None` selects `.env`). Returns `StoragePolicy`, whose entries contain only
`storage`: type (`Any`, `Encrypted`, `Plaintext`), required, and strict.
Type defaults to Any. Required and strict follow `policy`: per-key
override, selected file setting, root setting, then false. There are no redaction rules.
Pass it to `storagecheck` with the original stored strings before decryption.

### `storagecheck(policy, scanned)`

Checks original stored strings against `storagepolicy` rules and returns
`checked` and `errors`. No stdout redaction is applied. Use `check` with
`policy` for resolved environment validation and redaction.

### `profile`

`ProfileOptions::default()` snapshots the process environment; clear `process_env`
to ignore it.

`profile(source, &ProfileOptions)` returns comma-separated filenames. Selection
precedence matches Node: explicit `f`, explicit `profile`, inherited
`DOTENV_FILE` / `DOTENV_PATH` / `DOTENV_F`, then the first nonempty environment
selector. The default selectors are `DOTENV_ENV`, `APP_ENV`, `RAILS_ENV`,
`RACK_ENV`, `MIX_ENV`, and `NODE_ENV`. Override them with `environment_keys`.
Without a selection, the development profile wins, falling back to `.env`.
Unknown selected profiles fail. Normalized duplicates preserve the first path
spelling and order. Filenames must be literal, without globs or interpolation.

```rust
use dotenvx_primitives::{profile, ProfileOptions};

let files = profile(
    r#"profiles.production = [".env.production", ".env"]"#,
    &ProfileOptions {
        profile: Some("production".into()),
        ..Default::default()
    },
)?;
assert_eq!(files, ".env.production,.env");
```

An explicit empty `f` or selected empty profile selects no files.

### `redact`

`redact(text, secrets)` performs case-sensitive literal replacement in one
complete string. Empty secrets are ignored. Overlapping matches are merged
before replacement so partial secrets cannot leak; adjacent matches each get
a marker. Stream buffering belongs to the caller.

```rust
use dotenvx_primitives::redact;

assert_eq!(redact("token=abc123", &["abc123"]), "token=[REDACTED]");
```

### `decrypt`

Decrypts a Classic or v3 ciphertext with its matching private key. Plain values
pass through unchanged.

```rust
use dotenvx_primitives::decrypt;

let plaintext = decrypt(private_key, encrypted_value)?;
```

Errors expose stable dotenvx codes:

```rust
let error = decrypt("", encrypted_value).unwrap_err();
assert_eq!(error.code(), "MISSING_PRIVATE_KEY");
```

### `derive`

Derives the public key for a private key: compressed secp256k1 for existing keys,
or the ML-KEM public-key envelope for a private seed envelope.

```rust
use dotenvx_primitives::derive;

let public_key = derive(private_key)?;
```

### `encrypt`

Encrypts a UTF-8 value using the algorithm declared by the public key.
A Classic secp256k1 public key produces an
`encrypted:` value. A v3 public key produces a versioned ciphertext.

```rust
use dotenvx_primitives::encrypt;

let encrypted_value = encrypt(public_key, "World")?;
```

Encryption is randomized, so encrypting the same value twice produces
different ciphertexts.

### ML-KEM-768

ML-KEM-768 with AES-256-GCM is built in alongside secp256k1.
Algorithm selection, key generation, key identity/custody handling, encryption,
and decryption live in the same crypto dispatch as the secp256k1 implementation.

```rust
use dotenvx_primitives::{keypair_for_algorithm, derive, encrypt, decrypt};

let keys = keypair_for_algorithm("mlkem768")?;
assert_eq!(derive(&keys.private_key)?, keys.public_key);
let ciphertext = encrypt(&keys.public_key, "World")?;
assert_eq!(decrypt(&keys.private_key, &ciphertext)?, "World");
```

`encryption_algorithm(public_key, requested_algorithm)` validates explicit
algorithm selections against existing keys; it defaults to secp256k1 only when
neither a key nor algorithm was supplied. It rejects conflicting or unknown algorithms. Readers infer the suite from the ciphertext envelope.

ML-KEM public keys, 64-byte private seeds, and ciphertext payloads use canonical
standard Base64 with padding. The 10-character KID is a case-sensitive public-key
payload prefix. AES-GCM uses a 16-byte nonce and 16-byte tag; the current envelope
passes empty AAD. Malformed envelopes, wrong keys/KIDs, and authentication
failures return errors rather than plaintext. Unknown versioned ciphertext is
still recognized as encrypted.

### `encrypted`

Recognizes the case-sensitive `encrypted:` and `DOTENV-CIPHERTEXT-` prefixes.
`ENCRYPTED_PREFIX` is the Classic prefix.

```rust
use dotenvx_primitives::{encrypted, ENCRYPTED_PREFIX};

assert_eq!(ENCRYPTED_PREFIX, "encrypted:");
assert!(encrypted("encrypted:abc123"));
assert!(!encrypted("World"));
```

### `evaluate`

Evaluates shell command substitutions and removes trailing newlines from
command output.

```rust
use dotenvx_primitives::{evaluate, EvaluateOptions};

let value = evaluate(
    "HELLO=$(printf World)",
    &EvaluateOptions::default(),
)?;

assert_eq!(value, "HELLO=World");
```

`EvaluateOptions` supplies environment values to the command:

```rust
pub struct EvaluateOptions {
    pub process_env: HashMap<String, String>,
    pub running_parsed: HashMap<String, String>,
}
```

Failed commands return `COMMAND_SUBSTITUTION_FAILED`.

### `expand`

Expands `$NAME`, `${NAME}`, default-value expressions, and alternate-value
expressions.

```rust
use dotenvx_primitives::{expand, ExpandOptions};
use std::collections::HashMap;

let options = ExpandOptions {
    process_env: HashMap::from([
        ("USER".to_owned(), "scott".to_owned()),
        ("PASS".to_owned(), "secret".to_owned()),
    ]),
    ..Default::default()
};

assert_eq!(
    expand("postgres://${USER}:$PASS@localhost", &options),
    "postgres://scott:secret@localhost"
);
```

Supported operators:

- `${NAME:-fallback}` uses the fallback when missing or empty.
- `${NAME-fallback}` uses the fallback when missing.
- `${NAME:+alternate}` uses the alternate when present and non-empty.
- `${NAME+alternate}` uses the alternate when present.

`ExpandOptions::overload` controls whether progressively parsed values or the
existing process environment takes precedence.

### `keypair`

Generates a new keypair or restores one from an existing private key.

```rust
use dotenvx_primitives::keypair;

let generated = keypair(None)?;
let restored = keypair(Some(&generated.private_key))?;

assert_eq!(generated.public_key, restored.public_key);
```

New keypairs contain v3-prefixed `private_key` and `public_key` strings.

### `keyring`

Build a map whose keys are public keys and whose values are their matching
private keys.

```rust
use dotenvx_primitives::{keyring, KeyringOptions};
use std::collections::HashMap;

let ring = keyring(&KeyringOptions {
    process_env: HashMap::from([(
        "DOTENV_PRIVATE_KEY".to_owned(),
        private_key.to_owned(),
    )]),
    ..Default::default()
})?;
```

`KeyringOptions::default()` captures the current process environment and reads
`.env.keys` from the current working directory.
Missing or unreadable key files are silently ignored. Set `key_files` to override
the paths, or to an empty vector to disable file reads.

`KeyringOptions` supports:

```rust
pub struct KeyringOptions {
    pub process_env: HashMap<String, String>,
    pub ring: HashMap<String, String>,
    pub key_files: Vec<PathBuf>,
}
```

Private-key values may be repeated or comma-separated. Invalid private keys
are ignored. Public keys without a matching private key remain in the ring
with an empty value.

### `match`

Creates a matcher supporting `*` and `?` patterns plus ignored patterns.
Because `match` is a Rust keyword, call it as `r#match`.

```rust
use dotenvx_primitives::r#match;

let is_allowed = r#match(&["DOTENV_*"], &["DOTENV_PRIVATE_*"]);

assert!(is_allowed("DOTENV_PUBLIC_KEY"));
assert!(!is_allowed("DOTENV_PRIVATE_KEY"));
```

The lower-level `matches(value, patterns, ignored)` helper is also available.

### `parse`

Parse dotenv source while applying expansion, overload precedence, selective
decryption, and injected-versus-existing classification.

```rust
use dotenvx_primitives::{parse, ParseOptions};
use std::collections::HashMap;

let result = parse(
    "A=file\nB=$A\nHELLO=World",
    &ParseOptions {
        process_env: HashMap::new(),
        ..Default::default()
    },
);

assert_eq!(
    result.parsed["B"],
    "file"
);
```

`parse()` automatically calls `keyring()` with the supplied `process_env` and
`ring`, reading `.env.keys` from the current working directory by default.
Missing or unreadable key files are silently ignored. Override `key_files` to
use other paths, or supply an empty vector to disable file reads. The caller
still supplies the dotenv source string.

`ParseOptions::default()` captures the current process environment, including
`DOTENV_PRIVATE_KEY*` values, for key discovery, expansion, and precedence.
Existing environment values take precedence unless `overload` is enabled.
Explicitly supplying `process_env` replaces this snapshot; use `HashMap::new()`
to ignore the process environment. The snapshot is taken when the options are
created. Environment entries that are not valid Unicode are skipped.

`ParseOptions` supports:

```rust
pub struct ParseOptions {
    pub process_env: HashMap<String, String>,
    pub overload: bool,
    pub include_keys: Vec<String>,
    pub exclude_keys: Vec<String>,
    pub ring: HashMap<String, String>,
    pub key_files: Vec<PathBuf>,
}
```

The result contains:

```rust
pub struct ParseResult<T = String> {
    pub parsed: HashMap<String, T>,
    pub injected: HashMap<String, T>,
    pub existed: HashMap<String, T>,
    pub errors: Vec<Error>,
}
```

`parse()` returns `ParseResult<String>`, so values are ordinary strings:

```rust
for (key, value) in &result.parsed {
    println!("{key}={value}");
}
```

### `parsearrays`

Use `parsearrays(src, options)` to preserve duplicate assignments as arrays.
It accepts the same `ParseOptions` and returns `ParseResult<Vec<String>>`.
All three maps (`parsed`, `injected`, and `existed`) contain vectors, even for
keys with a single assignment. `parse()` keeps the last value instead.

```rust
use dotenvx_primitives::{parsearrays, ParseOptions};

let result = parsearrays("HELLO=World\nHELLO=Rust", &ParseOptions::default());
assert_eq!(result.parsed["HELLO"], vec!["World", "Rust"]);
```

Both functions automatically build a keyring and share expansion, decryption,
and precedence behavior. Exclusion patterns win over inclusion patterns.

Migration: replace `array: true` with a call to `parsearrays()` and remove
`array` from `ParseOptions`. `Value` and its `as_str()` helper are no longer
needed; values are directly `String` or `Vec<String>`.

### `publickeys`

Extracts the final value of every `DOTENV_PUBLIC_KEY*` assignment while
preserving key order.

```rust
use dotenvx_primitives::publickeys;

let keys = publickeys(
    "DOTENV_PUBLIC_KEY=public-a\n\
     DOTENV_PUBLIC_KEY_PRODUCTION=public-b",
);

assert_eq!(keys, vec!["public-a", "public-b"]);
```

### `scan`

Scans dotenv assignments without applying expansion or decryption. Duplicate
values and their comments are preserved in source order.

```rust
use dotenvx_primitives::{scan, ScanOptions};

let result = scan(
    "HELLO=first\nHELLO=second # optional",
    &ScanOptions::default(),
);

assert_eq!(result.scanned["HELLO"], vec!["first", "second"]);
assert_eq!(
    result.comments["HELLO"],
    vec![None, Some("optional".to_owned())]
);
```

`ScanOptions` supports `include_keys` and `exclude_keys` glob patterns.

### `sealed(source, policy)`

Returns `true` when every non-metadata value is encrypted, empty or whitespace-only,
or begins with `op://` (1Password) or `bw://` (Bitwarden Password Manager).
`DOTENV_PUBLIC_KEY*` and `*_PLAIN` values are allowed to remain plaintext.
Empty source is considered sealed. Every duplicate assignment is checked.
Use `sealed(src, Some(&storagepolicy(source, file)?))` to apply per-file
storage rules. `plaintext` permits plaintext, `encrypted` overrides `_PLAIN`, and
`any` uses the suffix convention. Existing ciphertext remains accepted.
Secret references are recognized by their case-sensitive prefix; they are not
resolved or validated against the provider. Other URLs, variable references, and
command substitutions are not exempt.

```rust
use dotenvx_primitives::sealed;

assert!(sealed("HELLO=encrypted:abc123", None));
assert!(!sealed("HELLO=World", None));
```


### `remove`

Removes every assignment for the given key. It preserves surrounding lines,
comments, multiline values for other keys, and CRLF line endings. If the key
is missing, the source is returned unchanged.

```rust
use dotenvx_primitives::remove;

let updated = remove(
    "HELLO=one\nFOO=bar\nHELLO=two\n",
    "HELLO",
);

assert_eq!(updated, "FOO=bar\n");
```

### `upsert`

Inserts a missing assignment or replaces all occurrences of an existing key.
It preserves existing quote style, export prefixes, multiline values, and
CRLF line endings.

```rust
use dotenvx_primitives::upsert;

let updated = upsert(
    "HELLO=one\nHELLO=two",
    "HELLO",
    &["uno", "dos"],
)?;

assert_eq!(updated, "HELLO=uno\nHELLO=dos");
```

Keys are optional by default. Set root `required = true` to require declared keys
and nonblank values for supplied undeclared keys. Per-key `required = false` or
`optional = true` overrides that default; `required = true` or `optional = false`
requires an individual key. Strictness affects diagnostics, not whether a key is
required. Root `required` accepts only booleans and cannot be set inside file blocks.

Compiled policies include a reserved `keys["*"]` entry with complete `env` and `stdout` defaults. Named keys remain fully resolved. The wildcard is
not a required variable declaration. Application variable names must be valid environment identifiers.

## Development

Run the Rust crate tests and the conformance suite from the Forge root.

```sh
npm run test:dotenvx-primitives
```

Forge builds, tests, and publishes the crate from a `primitives-vX.Y.Z` tag.

## Injection summaries

`injectsummary(count, &[".env"])` retains its filename-only API.
`injectsummary_with_metadata(count, &rows)` accepts `InjectSummaryFile` rows
containing `filepath`, `public_keys`, and `key_custodies` (provider labels). It matches the JavaScript metadata formatting:

```text
⟐ injected env (3) from .env (031 F20) via Armor ⛨
```

`injectsummary_sources(&rows)` returns `InjectSummarySources { files, suffix }`
for encrypt/decrypt messages. Sources are deduplicated in first-seen order.
Supply public metadata only; formatting performs no key lookup or logging.
