[![dotenvx](https://dotenvx.com/banner.png?v2)](https://dotenvx.com)

*Secure Dotenv*–from the creator of [`dotenv`](https://github.com/motdotla/dotenv).

* Encrypt
* Commit
* Ship

[Quickstart](#quickstart) · [API](https://docs.rs/dotenvx-official) · [Source](https://docs.rs/crate/dotenvx-official/latest/source/) · [Changelog](https://docs.rs/crate/dotenvx-official/1.1.10/source/CHANGELOG.md)

## Quickstart

With Rust and Cargo installed, create a binary crate and add the
`dotenvx-official` dependency.

```sh
cargo new hello-dotenvx
cd hello-dotenvx
cargo add dotenvx-official
echo 'HELLO=World' > .env
```

```rust
// src/main.rs
fn main() -> std::io::Result<()> {
    let env = dotenvx_official::load()?;
    println!("Hello {}", env["HELLO"]);
    Ok(())
}
```

Run the program. It prints `Hello World`.

```sh
cargo run
```

## Loading files

`dotenvx_official::load()` returns an `io::Result<HashMap<String, String>>`.
Read configuration from the returned map. It includes existing process
environment values, which take precedence over file values. When files share a
key, the first file wins. The function leaves the process environment alone. Loading problems, such as a
missing file or a value that fails to decrypt, are printed to stderr and loading
continues, as in the other dotenvx SDKs.

Use `load_with` to change that. `strict: true` (or `strict = true` in
Dotenv.toml) returns the first problem as an error. `exec` runs `$(...)`
command substitution, which is off by default, and `expand: Some(false)` turns
off `${VAR}` expansion.

```rust
let env = dotenvx_official::load_with(dotenvx_official::Options {
    strict: true,
    exec: Some(true),
    ..Default::default()
})?;
```

Paths are relative to the working directory. With the default settings,
`load()` selects files in this order:

1. `DOTENV_FILE`, then `DOTENV_PATH`. Each accepts a comma-separated list.
2. Files matching exported private-key names. For example, `DOTENV_PRIVATE_KEY_PRODUCTION` selects `.env.production`.
3. `.env` in the working directory.

To opt into automatic file layering, set `DOTENV_CONVENTION` to `rails`,
`nextjs`, or `flow`. Set `DOTENV_QUIET=true` to silence the load summary.

## Loading encrypted files

From the Quickstart directory, encrypt `.env` with the [dotenvx CLI](https://dotenvx.com/docs/install).

```sh
dotenvx encrypt
cargo run
```

The program still prints `Hello World`. With the default CLI installation,
`load()` finds the new private key in `.env.keys` next to `.env`.

Commit the encrypted `.env` file and keep `.env.keys` out of Git.
On your deployment platform, set `DOTENV_PRIVATE_KEY` to the matching private
key in your secret settings. The same `load()` call returns the decrypted values.

&nbsp;

## Design

Three widely used and proven primitives make up Dotenvx's design. Git, .env, and secp256k1.

We chose git because it is the best way to deliver digital goods. It is the container ship of the digital world. All code travels on its ships. Why not secrets? Why invent an inferior secrets delivery mechanism when the world class one is right there at your fingertips.

We chose .env because it is the open standard for loading secrets into code. It represents environment variables, the core primitive that all secrets end up injected into at runtime of code.

Lastly, we needed to choose an encryption algorithm. Encryption of the values inside the .env file would allow us to place those values with code, leveraging git's distribution advantages while still following the twelve-factor config – by separating the decryption key from the code (environment).

It was important that we choose a proven, simple, asymmetric standard with small keys. We chose secp256k1, battle-tested by Bitcoin for more than seventeen years. We made cryptography an opinionated choice so developers wouldn't have to. Encryption just worked.

The result is a system built entirely from primitives, developers already understand, and infrastructure they already use. Secrets can travel with code without becoming part of the code. Git distributes them, .env defines how apps consume them, and secp256k1 keeps their values unreadable. The kicker, all this works by setting a single private key on your infrastructure - no more risky async coordination of secrets, no more centralized downtime risk. Your secrets are always just there with your code, ready to be unlocked at runtime.

[Read the whitepaper →](https://dotenvx.com/dotenvx.pdf?v=README)

&nbsp;
