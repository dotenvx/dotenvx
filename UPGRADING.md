# Dotenvx 3.0.0 is coming December 15

On Tuesday, December 15, 2026, `curl -fsS https://dotenvx.sh | sh` is scheduled to start installing dotenvx 3.0.0 by default. Until then, it installs dotenvx 2.x. Existing installations keep their current version until you upgrade.

## Using `protect` or `precommit`?

These commands are optional in 3.0.0. After upgrading, add the features your Git hooks or CI jobs use. For example, if you use both:

```sh
dotenvx install --add protect,precommit
```

## Using your OS keychain?

If you store dotenvx private keys in your OS keychain, add `native` after upgrading so dotenvx can still retrieve them.

```sh
dotenvx install --add native
```

Questions? Email [support@dotenvx.com](mailto:support@dotenvx.com).
