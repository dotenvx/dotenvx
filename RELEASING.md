# Publication and verification

Forge builds and tests the exact release artifacts. SDK publication happens in
this public repository. CLI publication happens in Forge; its public install
checks run here too.

A successful publisher means the registry accepted the upload (or GitHub
accepted the Go module tag). Registry availability is a separate check. The
publish scripts do not poll for propagation. Cargo can still perform its own
built-in index wait; we add no extra crates.io polling.

Run **Verify public release** from `main` when you want to check availability:

```sh
gh workflow run verify-release.yml --repo dotenvx/dotenvx --ref main -f package=nodejs -f version=3.0.0-rc7
gh workflow run verify-release.yml --repo dotenvx/dotenvx --ref main -f package=cli -f version=3.0.0-rc6
```

Choose `cli`, `nodejs`, `next-env`, `go`, `primitives`, `rust`, `python`, or `ruby`.
Use an exact version without a tag prefix. The workflow checks once, without
publishing credentials, retries, or sleeping runners. It has no automatic or
scheduled trigger.

SDK checks compare registry contents with the manifest at the immutable release
tag. npm checks also verify the requested channel. A later release may have
moved that channel; inspect it rather than retagging an older version. CLI checks
exercise the public installer on Linux/macOS and the checksum-verified Windows
ZIP, then check the version, `get`, `run`, and nested invocations.

If the registry is still processing an accepted upload, rerun only verification
later. Do not bump, republish, or move tags to fix propagation delays. Changes to
publish scripts on `main` apply to future release tags; existing tags retain
their original code.
