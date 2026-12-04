# Development and releases

This module uses `github.com/dotenvx/dotenvx/dotenvx-go`. Existing users of
`github.com/dotenvx/dotenvx-go` must update their imports and module dependency.
The package name remains `dotenvx` and the API is unchanged.

The module includes four prebuilt static libraries for cgo on macOS and glibc
Linux (amd64 and arm64). Consumers need Go 1.22+ and a C compiler, without a Rust
toolchain or installation hook. Native libraries must stay in Git so standard
Go proxies can distribute and checksum the complete module; do not use Git LFS.

Run `python3 scripts/release.py validate` to verify the snapshot. With cgo and
a C compiler, run `go test ./...` and `python3 scripts/release.py test-install`.
The latter tests a separate consumer through a local module proxy, with no
replace directive or source checkout. `CGO_ENABLED=0 go test ./...` checks the
unsupported-platform error without linking a native library.

The upstream build tests all four targets, syncs only this subtree, and pushes
`go-vX.Y.Z` here. This is a staging tag. The public `go.yml` then tests both
minimum and current Go versions across all four targets and checks no-cgo
behavior. Only after those tests pass does it create `dotenvx-go/vX.Y.Z`, the
Go module's release tag. It then verifies the real Go proxy/checksum path serves
the same files. No registry token or trusted-publisher configuration is needed.

Manual runs default to `publish=false`; publication retries must run from the
matching staging tag with publish=true. Existing module tags cannot be moved.
If proxy propagation fails after tag creation, rerun the same workflow.
