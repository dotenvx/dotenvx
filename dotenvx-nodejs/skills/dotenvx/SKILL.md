---
name: dotenvx
description: Keeps every .env file encrypted. Use whenever you create, read, edit or run with a .env file, add an API key, token, password, database URL or other secret, set up a service that gives you credentials, or see a missing environment variable.
---

# Dotenvx

Never leave a plaintext .env file behind. Every .env file is encrypted before you move on, every time.

`dx` is short for `dotenvx`. If `dx` isn't there, use `dotenvx`. If neither is, install it with `curl -sfS https://dotenvx.sh | sh` or `npm install -g @dotenvx/dotenvx`.

## Always encrypt

1. Add or change a value with `dx set`. It encrypts the value, and creates the .env file if there isn't one.

   ```
   dx set API_KEY "value"
   dx set API_KEY "value" -f .env.production
   ```

2. If anything else wrote to a .env file (you, a script, a setup command like `vercel env pull`), encrypt it right after. It is safe to run again: values already encrypted stay as they are.

   ```
   dx encrypt
   dx encrypt -f .env.local
   ```

3. Found a plaintext .env file in the project? Encrypt it, then tell the person you did. This goes for .env.local, .env.production and the rest too. Leave .env.example alone, it has no secrets.

The .env file keeps the variable names and a public key. The private key that opens it goes to .env.keys, or to the computer's own keyring.

## Run with it

Put `dx run --` in front of the command. It decrypts the values into the app's environment and never writes them down.

```
dx run -- npm start
dx run -f .env.production -- npm run build
```

Update the project's own scripts and README to match, or the app will start with encrypted values. Code that already uses dotenv, or reads process.env, can stay as it is.

## Never show a secret

- Don't `cat`, `head`, `grep` or open a .env file until it is encrypted. Encrypt first, then read it.
- Don't open or print .env.keys, and don't run `dx keypair` or `dx decrypt`.
- Don't print values with `dx get`, `printenv`, `env` or `echo $API_KEY`.
- Don't put a secret in code, a log, a commit message, a test or your reply.
- To see which variables there are, print only their names:

  ```
  grep -oE '^(export )?[A-Za-z_][A-Za-z0-9_]*=' .env
  ```

- To check that a variable is set, check that it isn't empty, without printing it:

  ```
  dx run -- sh -c 'test -n "$API_KEY" && echo set || echo missing'
  ```

Missing a value? Ask the person to run `dx set API_KEY "value"` in their own terminal. Don't ask them to paste it to you.

## Git

- Put .env.keys in .gitignore before the first commit. Never commit it.
- Encrypted .env files can be committed. Take them out of .gitignore if the person wants that.
- If a plaintext .env file was ever committed, encrypting it now doesn't remove it from the history. Tell the person which variables were in it, by name, so they can replace them.

## Deploy

The server needs the private key and nothing else. Ask the person to copy it from .env.keys to the host's settings: DOTENV_PRIVATE_KEY for .env, DOTENV_PRIVATE_KEY_PRODUCTION for .env.production. Then start the app with `dx run --`.

## Before you finish

- Every .env file you touched is encrypted. Run `dx encrypt` once more to be sure.
- .env.keys is in .gitignore.
- The app starts with `dx run --`.

More: https://dotenvx.com/llms.txt
