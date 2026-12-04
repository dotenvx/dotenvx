# Development and releases

`next-env/` contains the JavaScript source and tests for `@dotenvx/next-env`.
Native addons and the generated bundle are kept in release assets.

Run `npm ci --ignore-scripts`, then `npm run release:check` in this folder.
Before the first source handoff, checks use the existing exact npm version's
native addons and rebuild this folder's JavaScript. This mode cannot publish.
After a handoff, checks download and verify the exact release tarball instead.
Checks also restore the validated runtime files into ignored `dist/` for local use.

The upstream build tests five native platforms, syncs only this folder's runtime
snapshot, uploads the verified npm tarball, and atomically pushes `main` and
`next-env-vX.Y.Z`. Public publishing policy and scripts remain in this repo.

`.github/workflows/next-env.yml` tests the tarball on five platforms with Node
20 and 24, including the embedded-addon fallback, before requesting npm OIDC.
Manual runs default to `publish=false`; publishing retries must run from the
matching release tag. Identical versions are skipped and conflicting versions
fail. Only this package's `latest` tag advances; other tags are preserved.
The main `@dotenvx/dotenvx` RC pipeline is independent.

Configure the npm trusted publisher for `@dotenvx/next-env` with organization
`dotenvx`, repository `dotenvx`, workflow `next-env.yml`, and environment
`release`. Enable direct publishing and leave dist-tag management disabled.
