[![dotenvx](https://dotenvx.com/banner.png?v2)](https://dotenvx.com)

*Secure Dotenv*–from the creator of [`dotenv`](https://github.com/motdotla/dotenv).

* Encrypt
* Commit
* Ship

[Quickstart](#quickstart) · [API](https://pkg.go.dev/github.com/dotenvx/dotenvx/dotenvx-go) · [Source](https://github.com/dotenvx/dotenvx/tree/main/dotenvx-go) · [Changelog](CHANGELOG.md)

## Quickstart

Use Go 1.22 or later with cgo enabled and a C compiler. The module includes the
native library for macOS and glibc Linux on amd64 and arm64.

Create a module, install dotenvx, and add a value to `.env`.

```sh
mkdir hello-dotenvx
cd hello-dotenvx
go mod init hello-dotenvx
go get github.com/dotenvx/dotenvx/dotenvx-go
echo 'HELLO=World' > .env
```

```go
// main.go
package main

import (
	"fmt"
	"log"
	"os"

	"github.com/dotenvx/dotenvx/dotenvx-go"
)

func main() {
	if err := dotenvx.Load(); err != nil {
		log.Fatal(err)
	}
	fmt.Println("Hello", os.Getenv("HELLO"))
}
```

Run the program. It prints `Hello World`.

```sh
go run .
```

## Loading files

| Call | Result | If a variable is set more than once |
| --- | --- | --- |
| `dotenvx.Load(files...)` | Sets process environment variables | The existing environment wins, then the first file |
| `dotenvx.Overload(files...)` | Sets process environment variables | The last file wins, including over the existing environment |
| `dotenvx.Read(files...)` | Returns a map of file values and leaves the process environment alone | The last file wins |

Pass paths directly, for example `dotenvx.Load(".env.production", ".env")`.
Loading problems, such as a missing file or a value that fails to decrypt, are
printed to stderr and loading continues, as in the other dotenvx SDKs.

`LoadWith`, `OverloadWith`, and `ReadWith` take `dotenvx.Options`. `Strict: true`
(or `strict = true` in Dotenv.toml) returns the first problem as an error. `Exec`
runs `$(...)` command substitution, which is off by default, and `Expand` set
to false turns off `${VAR}` expansion.

```go
exec := true
err := dotenvx.LoadWith(dotenvx.Options{Strict: true, Exec: &exec}, ".env")
```
With the default settings, all three functions select files in this order:

1. Paths passed to the function.
2. `DOTENV_FILE`, then `DOTENV_PATH`. Each accepts a comma-separated list.
3. Files matching exported private-key names. For example, `DOTENV_PRIVATE_KEY_PRODUCTION` selects `.env.production`.
4. `.env` in the working directory.

To opt into automatic file layering, set `DOTENV_CONVENTION` to `rails`,
`nextjs`, or `flow`. Set `DOTENV_QUIET=true` to silence the load summary.

## Loading encrypted files

From the Quickstart directory, encrypt `.env` with the [dotenvx CLI](https://dotenvx.com/docs/install).

```sh
dotenvx encrypt
go run .
```

The program still prints `Hello World`. With the default CLI installation,
the SDK finds the new private key in `.env.keys` next to `.env`.

Commit the encrypted `.env` file and keep `.env.keys` out of Git.
On your deployment platform, set `DOTENV_PRIVATE_KEY` to the matching private
key in your secret settings. The same `Load()` call decrypts the file at runtime.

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
