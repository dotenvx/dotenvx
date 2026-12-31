[![dotenvx](https://dotenvx.com/banner.png?v2)](https://dotenvx.com)

*Secure Dotenv*–from the creator of [dotenv](https://github.com/motdotla/dotenv).

[Install](https://dotenvx.com/docs/install/) · [Quickstart](https://dotenvx.com/docs/quickstart/) · [Docs](https://dotenvx.com/docs/) · [Pricing](https://dotenvx.com/pricing/)

[![downloads](https://img.shields.io/npm/dw/@dotenvx/dotenvx)](https://www.npmjs.com/package/@dotenvx/dotenvx)

&nbsp;

## Usage

```sh
$ dx encrypt
$ git commit -am "encrypted .env"
$ dx run -- yourapp
```

<a href="https://dotenvx.com/assets/img/screenshots/home/encrypt.gif"><img src="https://dotenvx.com/assets/img/screenshots/home/encrypt.gif" alt="A plain .env file being encrypted: line by line, each secret scrambles and turns into ciphertext." width="640"></a>

&nbsp;

## Install

```sh
curl -sfS https://dotenvx.sh | sh
```

| Or with | Run |
| :-- | :-- |
| npm | `npm install @dotenvx/dotenvx` |
| Brew | `brew tap dotenvx/brew && brew trust dotenvx/brew && brew install dotenvx` |
| Windows | `winget install dotenvx` |
| Docker | `docker run --rm -v "$(pwd):/app" dotenv/dotenvx help` |

[More ways to install →](https://dotenvx.com/docs/install/)

&nbsp;

## How it works

**Encrypt** your .env file. The values become ciphertext and only your private key can unlock them. The key goes in your OS keyring.

```sh
$ dx encrypt
◈ encrypted .env (039 D06) — private key stored in Keychain
```

**Commit** it with your code. It's safe. Now you can securely share secrets through git.

```sh
$ git add -f .env
$ git commit -m "encrypt .env"
```

**Ship** your code and secrets together. Dotenvx decrypts your secrets and injects them into your app at runtime. Any language, framework, or platform.

```sh
$ dx run -- node index.js
⟐ injected env (2) from .env (039 D06) — private key stored in Keychain
Hello Secret
```

&nbsp;

## Node.js

Use it in code just like dotenv.

```js
// index.js
require('@dotenvx/dotenvx').config()
// or import '@dotenvx/dotenvx/config' // for esm

console.log(`Hello ${process.env.HELLO}`)
```

[Node.js guide →](https://dotenvx.com/docs/nodejs/)

&nbsp;

## Guides

| For | Guides |
| :-- | :-- |
| **JavaScript** | [Node.js](https://dotenvx.com/docs/nodejs/) · [Next.js](https://dotenvx.com/docs/nextjs/) · [Vite](https://dotenvx.com/docs/vite/) · [Astro](https://dotenvx.com/docs/astro/) · [Nuxt](https://dotenvx.com/docs/nuxt/) · [SvelteKit](https://dotenvx.com/docs/sveltekit/) · [NestJS](https://dotenvx.com/docs/nestjs/) · [Expo](https://dotenvx.com/docs/expo/) · [Bun](https://dotenvx.com/docs/bun/) |
| **Languages** | [Python](https://dotenvx.com/docs/python/) · [Ruby](https://dotenvx.com/docs/ruby/) · [Go](https://dotenvx.com/docs/go/) · [Rust](https://dotenvx.com/docs/rust/) · [PHP](https://dotenvx.com/docs/php/) · [Java](https://dotenvx.com/docs/java/) · [.NET](https://dotenvx.com/docs/dotnet/) |
| **Coding agents** | [Claude](https://dotenvx.com/docs/claude/) · [Codex](https://dotenvx.com/docs/codex/) · [Cursor](https://dotenvx.com/docs/cursor/) |
| **Ship it** | [Docker](https://dotenvx.com/docs/docker/) · [GitHub Actions](https://dotenvx.com/docs/github-actions/) · [Cloudflare](https://dotenvx.com/docs/cloudflare/) · [Any host](https://dotenvx.com/docs/deploy/) |

[All guides →](https://dotenvx.com/docs/guides/) · [CLI reference →](https://dotenvx.com/docs/cli/) · [SDK reference →](https://dotenvx.com/docs/sdk/)

&nbsp;

## Custody

Anyone with a private key can decrypt your secrets. Choose where yours live.

| Custody | Where your private keys live |
| :-- | :-- |
| [**Keyring**](https://dotenvx.com/docs/custody/keyring/) | macOS Keychain, Windows Credential Manager, or Linux Secret Service. The default. |
| [**Armor&nbsp;⛨**](https://dotenvx.com/docs/custody/armor/) | Off your team's devices. For software teams. |
| [**1Password**](https://dotenvx.com/docs/custody/1password/) | Your 1Password vault. Needs a [custom build](https://dotenvx.com/docs/cli/custom/). |
| [**Bitwarden**](https://dotenvx.com/docs/custody/bitwarden/) | Your Bitwarden vault. Needs a [custom build](https://dotenvx.com/docs/cli/custom/). |
| [**.env.keys**](https://dotenvx.com/docs/custody/env-keys/) | A file on your machine. |

&nbsp;

## Pricing

| Product | What it does | Price |
| :-- | :-- | --: |
| [**Dotenvx**](https://dotenvx.com/docs/install/) | Encrypts your .env files. Open source. | Free |
| [**Pulse&nbsp;⎍**](https://dotenvx.com/pulse/) | Your last 30 days with Dotenvx, drawn as a pulse. | Free |
| [**Custom&nbsp;⌬**](https://dotenvx.com/custom/) | Adds or removes features in your build. | 10¢/build |
| [**Backup&nbsp;✛**](https://dotenvx.com/backup/) | An end-to-end encrypted copy of your private keys. | $1/mo |
| [**Armor&nbsp;⛨**](https://dotenvx.com/armor/) | Guards your team's keys. Up to 9 people. | $10/mo |
| [**Armor&nbsp;Heavy&nbsp;⛨**](https://dotenvx.com/armor/) | For teams of 10+. Adds human approval and remote decryption. | $100/mo |

&nbsp;

## Design

Three widely used and proven primitives make up Dotenvx's design. Git, .env, and secp256k1.

Git distributes your secrets, .env defines how apps consume them, and secp256k1, battle-tested by Bitcoin for more than seventeen years, keeps their values unreadable. Secrets travel with code without becoming part of the code.

[Read the whitepaper →](https://dotenvx.com/dotenvx.pdf?v=README)

&nbsp;

## FAQ

<details><summary>Is it safe to commit an encrypted .env file to code?</summary><br>

Yes. Each value is encrypted with its own AES-256 key, and only your private key can unlock them. Keep that key out of git, and a leaked repo isn't a leaked secret.

</details>
<details><summary>How does encryption work?</summary><br>

Dotenvx uses Elliptic Curve Integrated Encryption Scheme (ECIES) to encrypt each secret with a unique ephemeral key. The public key in your .env encrypts. The private key, stored separately, decrypts. Read [the whitepaper](https://dotenvx.com/dotenvx.pdf?v=README) for more details.

</details>
<details><summary>Why am I getting the error <code>node: .env: not found</code>?</summary><br>

Node 20 and up has its own `--env-file` flag, and it raises this error when the file is missing. Use `--file` (or `-f`) with Dotenvx instead. [More context](https://github.com/dotenvx/dotenvx/issues/131)

</details>

&nbsp;

## Screenshots

<a href="https://dotenvx.com/assets/img/screenshots/home/dx.png"><img src="https://dotenvx.com/assets/img/screenshots/home/dx.png" alt="The dx command in a terminal, listing every Dotenvx command: run, get, set, encrypt, armor, backup, custom and more." width="640"></a>

<a href="https://dotenvx.com/assets/img/screenshots/home/editor.png"><img src="https://dotenvx.com/assets/img/screenshots/home/editor.png" alt="A project open in a text editor: an encrypted .env file on top and its Dotenv.toml below." width="640"></a>

<a href="https://dotenvx.com/assets/img/screenshots/home/protect.png?v4"><img src="https://dotenvx.com/assets/img/screenshots/home/protect.png?v4" alt="dx protect in a terminal: git refuses to add a plaintext .env, dx encrypt fixes it and the commit goes through, then git refuses to add .env.keys." width="640"></a>

&nbsp;

## Contributing

* [Issues](https://github.com/dotenvx/dotenvx/issues) – bugs and discussions
* [Pull requests](https://github.com/dotenvx/dotenvx/pulls)
* [support@dotenvx.com](mailto:support@dotenvx.com)
