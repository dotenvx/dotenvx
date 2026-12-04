const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { pathToFileURL } = require('node:url')
const { spawnSync } = require('node:child_process')
const { test } = require('node:test')
const sdk = require('..')
const classic = require('./fixtures/encrypted.json')
const root = path.resolve(__dirname, '..')
const entry = path.join(root, 'index.cjs')

function fixture (t, files = {}) {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), 'dotenvx-nodejs-'))
  t.after(() => fs.rmSync(cwd, { recursive: true, force: true }))
  for (const [name, value] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(cwd, name)), { recursive: true })
    fs.writeFileSync(path.join(cwd, name), value)
  }
  return cwd
}
function child (cwd, code, env = {}) {
  const inherited = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('DOTENV') && name !== 'NODE_OPTIONS'))
  const result = spawnSync(process.execPath, ['-e', code, entry], {
    cwd, env: { ...inherited, DOTENVX_NO_TELEMETRY: 'true', ...env }, encoding: 'utf8', timeout: 10000
  })
  assert.ifError(result.error)
  return result
}
function options (cwd, extra = {}) {
  return { cwd, processEnv: {}, quiet: true, ...extra }
}

test('config loads through Rust, expands values, and writes only to the selected environment', t => {
  const cwd = fixture(t, { '.env': 'HELLO=World\nEXPANDED="${HELLO}!"\nEXISTING=file\n' })
  const target = { EXISTING: 'host' }
  const result = sdk.config(options(cwd, { processEnv: target }))
  assert.deepEqual(result.parsed, { HELLO: 'World', EXPANDED: 'World!', EXISTING: 'host' })
  assert.deepEqual(target, result.parsed)
  assert.equal(result.error, undefined)
  assert.notEqual(process.env.EXPANDED, 'World!')
  assert.equal(sdk.config(options(cwd, { processEnv: target, override: true })).parsed.EXISTING, 'file')
})

test('classic and 3.0 ciphertext decrypt from local files without exporting private keys', t => {
  const public3 = `DOTENV-PUBLIC-KEY-3-SECP256K1-${classic.publicKey}`
  const private3 = `DOTENV-PRIVATE-KEY-3-SECP256K1-${classic.privateKey}`
  const cipher3 = `DOTENV-CIPHERTEXT-3-SECP256K1-AES256GCM-${classic.publicKey.slice(0, 10)}-${classic.ciphertext.slice('encrypted:'.length)}`
  for (const [publicKey, privateKey, ciphertext] of [[classic.publicKey, classic.privateKey, classic.ciphertext], [public3 + '?custody=.env.keys', private3, cipher3]]) {
    const cwd = fixture(t, { '.env': `DOTENV_PUBLIC_KEY=${publicKey}\nHELLO=${ciphertext}\n`, '.env.keys': `DOTENV_PRIVATE_KEY=${privateKey}\n` })
    const target = {}
    assert.equal(sdk.config(options(cwd, { processEnv: target })).parsed.HELLO, 'World')
    assert.equal(target.DOTENV_PRIVATE_KEY, undefined)
    assert.equal(fs.readFileSync(path.join(cwd, '.env.keys'), 'utf8'), `DOTENV_PRIVATE_KEY=${privateKey}\n`)
  }
})

test('explicit key files, environment keys, and file URLs work', t => {
  const cwd = fixture(t, { '.env': `DOTENV_PUBLIC_KEY=${classic.publicKey}\nHELLO=${classic.ciphertext}\n`, 'keys/private': `DOTENV_PRIVATE_KEY=${classic.privateKey}\n` })
  const opts = options(cwd, { path: pathToFileURL(path.join(cwd, '.env')), envKeysFile: 'keys/private' })
  assert.equal(sdk.getSync('HELLO', opts), 'World')
  assert.equal(sdk.getSync('HELLO', options(cwd, { keyFiles: [], processEnv: { DOTENV_PRIVATE_KEY: classic.privateKey } })), 'World')
})

test('a pulled local key decrypts 3.0 ciphertext even while custody still names Armor', t => {
  const publicKey = `DOTENV-PUBLIC-KEY-3-SECP256K1-${classic.publicKey}?custody=armor`
  const privateKey = `DOTENV-PRIVATE-KEY-3-SECP256K1-${classic.privateKey}`
  const ciphertext = `DOTENV-CIPHERTEXT-3-SECP256K1-AES256GCM-${classic.publicKey.slice(0, 10)}-${classic.ciphertext.slice('encrypted:'.length)}`
  const source = `DOTENV_PUBLIC_KEY=${publicKey}\nHELLO=${ciphertext}\n`
  const cwd = fixture(t, { '.env': source, '.env.keys': `DOTENV_PRIVATE_KEY=${privateKey}\n` })
  const target = {}
  assert.equal(sdk.config(options(cwd, { processEnv: target, strict: true, noArmor: true })).parsed.HELLO, 'World')
  assert.equal(target.DOTENV_PRIVATE_KEY, undefined)
  assert.equal(fs.readFileSync(path.join(cwd, '.env'), 'utf8'), source)
})

test('ordered sources, inline sources, directories, and conventions use shared selection', t => {
  const cwd = fixture(t, { 'a.env': 'A=first\nSHARED=first\n', 'b.env': 'B=second\nSHARED=second\n', '.env': 'MODE=base\n', '.env.production': 'MODE=production\n' })
  assert.equal(sdk.getSync('SHARED', options(cwd, { path: ['a.env', 'b.env'] })), 'first')
  assert.equal(sdk.getSync('SHARED', options(cwd, { path: ['a.env', 'b.env'], overload: true })), 'second')
  assert.equal(sdk.getSync('SHARED', options(cwd, { path: 'ignored', envs: [{ type: 'envFile', value: 'a.env' }, { type: 'env', value: Buffer.from('SHARED=inline\n') }], override: true })), 'inline')
  assert.equal(sdk.getSync('MODE', options(cwd, { path: cwd })), 'base')
  assert.equal(sdk.getSync('MODE', options(cwd, { convention: 'nextjs', environment: 'production' })), 'production')
  assert.deepEqual(sdk.config(options(cwd, { envs: [] })).parsed, {})
})

test('implicit source and quiet settings honor environment options without changing caller options', t => {
  const cwd = fixture(t, { 'custom.env': 'HELLO=custom\n' })
  const target = { DOTENV_FILE: 'custom.env' }
  const opts = Object.freeze(options(cwd, { processEnv: target }))
  assert.equal(sdk.config(opts).parsed.HELLO, 'custom')
  const result = child(cwd, 'require(process.argv[1]).config(); console.log(process.env.HELLO)', { DOTENV_CONFIG_PATH: 'custom.env', DOTENV_QUIET: 'true' })
  assert.equal(result.status, 0, result.stderr)
  assert.equal(result.stdout, 'custom\n')
  assert.equal(result.stderr, '')
})

test('parse preserves 2.x plaintext fixture behavior and does not mutate its input environment', () => {
  const expected = [{ HELLO: 'World', A: 'host' }, { A: 'host', EMPTY: '' }, { QUOTED: 'hello # world', MULTI: 'one\ntwo' }, { A: 'host', B: 'host' }]
  let fixtureIndex = 0
  for (const source of ['HELLO=World\nA=${HELLO}\n', 'A=one\nA=two\nEMPTY=\n', 'QUOTED="hello # world"\nMULTI="one\\ntwo"\n', 'A=source\nB=${A:-fallback}\n']) {
    const env = { A: 'host' }
    assert.deepEqual(sdk.parse(source, { processEnv: env }), expected[fixtureIndex++])
    assert.deepEqual(env, { A: 'host' })
  }
  assert.deepEqual(sdk.parse(Buffer.from('\ufeffHELLO=World\r\n'), { processEnv: {} }), { HELLO: 'World' })
})

test('parse decrypts explicit private keys and never discovers key files or project policy', t => {
  const source = `DOTENV_PUBLIC_KEY=${classic.publicKey}\nHELLO=${classic.ciphertext}\n`
  const cwd = fixture(t, { '.env.keys': `DOTENV_PRIVATE_KEY=${classic.privateKey}`, 'Dotenv.toml': 'strict = true\nenv.REQUIRED = { required = true }\n' })
  const result = child(cwd, `
    const sdk = require(process.argv[1]);
    const source = ${JSON.stringify(source)};
    const missing = sdk.parse(source, { processEnv: {}, logLevel: 'silent' });
    const decoded = sdk.parse(source, { processEnv: {}, privateKey: ${JSON.stringify(classic.privateKey)} });
    console.log(JSON.stringify({missing: missing.HELLO, decoded: decoded.HELLO}));
  `)
  assert.equal(result.status, 0, result.stderr)
  assert.deepEqual(JSON.parse(result.stdout), { missing: classic.ciphertext, decoded: 'World' })
})

test('get and getSync resolve without injection and support structured and formatted output', async t => {
  const cwd = fixture(t, { '.env': 'HELLO=World\nQUOTE="it\'s fine"\n' })
  const opts = options(cwd)
  assert.equal(sdk.get, sdk.getSync)
  assert.equal(sdk.get('HELLO', opts), 'World')
  assert.equal(await sdk.get('HELLO', opts), 'World')
  assert.equal(sdk.getSync('MISSING', opts), undefined)
  assert.equal(sdk.getSync('toString', opts), undefined)
  assert.deepEqual(await sdk.get(undefined, opts), { HELLO: 'World', QUOTE: "it's fine" })
  assert.deepEqual(opts.processEnv, {})
  assert.equal(sdk.getSync(undefined, { ...opts, format: 'eval-export' }), "export HELLO='World'\nexport QUOTE='it'\\''s fine'")
  assert.equal(sdk.getSync(undefined, { ...opts, format: 'shell' }), "HELLO=World QUOTE=it's fine")
  assert.equal(sdk.getSync(undefined, { ...opts, format: 'colon' }), "HELLO:World QUOTE:it's fine")
  assert.equal(sdk.getSync('EXISTING', { ...opts, all: true, processEnv: { EXISTING: 'host' } }), 'host')
})

test('missing files return structured errors, strict loading throws before injection, and ignores are honored', t => {
  const cwd = fixture(t, { '.env': 'HELLO=World\n' })
  const result = sdk.config(options(cwd, { path: 'missing.env', logLevel: 'silent' }))
  assert.equal(result.error.code, 'MISSING_ENV_FILE')
  const target = {}
  assert.throws(() => sdk.config(options(cwd, { path: ['.env', 'missing.env'], strict: true, processEnv: target, logLevel: 'silent' })), error => error.code === 'MISSING_ENV_FILE')
  assert.deepEqual(target, {})
  assert.equal(sdk.config(options(cwd, { path: 'missing.env', strict: true, ignore: ['MISSING_ENV_FILE'], logLevel: 'silent' })).error, undefined)
})

test('Dotenv.toml fatal validation prevents partial environment injection', t => {
  const cwd = fixture(t, { '.env': 'HELLO=World\n', 'Dotenv.toml': 'strict = true\nenv.REQUIRED = { required = true }\n' })
  const target = {}
  assert.throws(() => sdk.config(options(cwd, { processEnv: target, logLevel: 'silent' })), /REQUIRED/)
  assert.deepEqual(target, {})
})

test('summary stays on stderr and quiet logging preserves application stdout', t => {
  const cwd = fixture(t, { '.env': 'HELLO=World\n' })
  const result = child(cwd, 'require(process.argv[1]).config(); console.log(process.env.HELLO)', { DOTENV_QUIET: 'false', DOTENV_CONFIG_QUIET: 'false' })
  assert.equal(result.status, 0, result.stderr)
  assert.equal(result.stdout, 'World\n')
  assert.equal(result.stderr, '⟐ injected env (1) from .env\n')
})

test('special property names cannot mutate a custom environment prototype', t => {
  const cwd = fixture(t, { '.env': '__proto__=safe\nconstructor=also-safe\n' })
  const target = {}
  sdk.config(options(cwd, { processEnv: target }))
  assert.equal(Object.getPrototypeOf(target), Object.prototype)
  assert.equal(Object.hasOwn(target, '__proto__'), true)
  assert.equal(target.__proto__, 'safe')
})

test('get synchronously resolves stored custody and does not export returned keys', { skip: process.platform === 'win32' }, t => {
  const cwd = fixture(t, { '.env': `DOTENV_PUBLIC_KEY=${classic.publicKey}\nHELLO=${classic.ciphertext}\n` })
  const bin = path.join(cwd, 'bin')
  fs.mkdirSync(bin)
  const executable = path.join(bin, 'dotenvx')
  const reply = JSON.stringify({ public_key: classic.publicKey, private_key: classic.privateKey, custody: '1password' })
  fs.writeFileSync(executable, `#!/bin/sh\n/bin/cat > "$SOURCE_AUDIT"\n/bin/sleep 0.2\nprintf '%s' '${reply}'\n`, { mode: 0o755 })
  const env = { DOTENVX_CLI: executable, SOURCE_AUDIT: path.join(cwd, 'audit') }
  let ticked = false
  const timer = setTimeout(() => { ticked = true }, 10)
  t.after(() => clearTimeout(timer))
  assert.equal(sdk.get('HELLO', options(cwd, { processEnv: env })), 'World')
  assert.equal(ticked, false)
  assert.equal(env.DOTENV_PRIVATE_KEY, undefined)
  assert.match(fs.readFileSync(env.SOURCE_AUDIT, 'utf8'), /HELLO=encrypted:/)
  const target = { ...env }
  sdk.config(options(cwd, { processEnv: target }))
  assert.equal(target.HELLO, 'World')
  assert.equal(target.DOTENV_PRIVATE_KEY, undefined)
})

test('SDK custody skips npm shims and falls back to the packaged standalone CLI', { skip: process.platform === 'win32' }, t => {
  const publicKey = `DOTENV-PUBLIC-KEY-3-SECP256K1-${classic.publicKey}?custody=future-provider`
  const ciphertext = `DOTENV-CIPHERTEXT-3-SECP256K1-AES256GCM-${classic.publicKey.slice(0, 10)}-${classic.ciphertext.slice('encrypted:'.length)}`
  const cwd = fixture(t, { '.env': `DOTENV_PUBLIC_KEY=${publicKey}\nHELLO=${ciphertext}\n` })
  const bin = path.join(cwd, 'bin')
  fs.mkdirSync(bin)
  const audit = path.join(cwd, 'shim-called')
  fs.writeFileSync(path.join(bin, 'dotenvx'), '#!/bin/sh\nprintf called > "$SHIM_AUDIT"\nexit 1\n', { mode: 0o755 })
  assert.throws(() => sdk.get('HELLO', options(cwd, { strict: true, logLevel: 'silent', noArmor: true, noNative: true, processEnv: { PATH: bin, SHIM_AUDIT: audit } })), error => error.code === 'DECRYPTION_FAILED')
  assert.equal(fs.existsSync(audit), false)
})

test('redaction masks console output and secrets split across stream writes', t => {
  const secret = 'nodejs-fixture-secret'
  const cwd = fixture(t, { '.env': `TOKEN=${secret}\n`, 'Dotenv.toml': 'env.TOKEN = { redacted = true }\n' })
  const result = child(cwd, `
    require(process.argv[1]).config({quiet:true});
    console.log({ token: process.env.TOKEN });
    process.stdout.write('nodejs-fixture-'); process.stdout.write('secret\\n');
    process.stderr.write(Buffer.from('nodejs-fixture-secret\\n'));
  `)
  assert.equal(result.status, 0, result.stderr)
  assert.doesNotMatch(result.stdout + result.stderr, new RegExp(secret))
  assert.match(result.stdout, /\[REDACTED\]/)
  assert.match(result.stderr, /\[REDACTED\]/)
})

test('custody delegates inline source and forwards provider controls without injecting them', { skip: process.platform === 'win32' }, t => {
  const cwd = fixture(t, { '.env': 'HELLO=unrelated-file\n' })
  const bin = path.join(cwd, 'bin')
  fs.mkdirSync(bin)
  const reply = JSON.stringify({ public_key: classic.publicKey, src: `DOTENV_PUBLIC_KEY=${classic.publicKey}\nHELLO=World\n` })
  fs.writeFileSync(path.join(bin, 'dotenvx'), `#!/bin/sh\ncat > "$SOURCE_AUDIT"\nprintf '%s' "$DOTENVX_NO_1PASSWORD|$DOTENVX_NO_BITWARDEN|$DOTENVX_NO_ARMOR|$DOTENVX_NO_NATIVE|$DOTENVX_ARMOR_TOKEN" > "$FLAGS_AUDIT"\nprintf '%s' '${reply}'\n`, { mode: 0o755 })
  const target = { DOTENVX_CLI: path.join(bin, 'dotenvx'), PATH: `${bin}${path.delimiter}${process.env.PATH}`, SOURCE_AUDIT: path.join(cwd, 'source'), FLAGS_AUDIT: path.join(cwd, 'flags') }
  const source = `DOTENV_PUBLIC_KEY=${classic.publicKey}\nHELLO=${classic.ciphertext}\n`
  const result = sdk.get('HELLO', options(cwd, { envs: [{ type: 'env', value: source }], processEnv: target, no1Password: true, noBitwarden: true, noArmor: true, noNative: true, token: 'fixture-token' }))
  assert.equal(result, 'World')
  assert.equal(fs.readFileSync(target.SOURCE_AUDIT, 'utf8'), source)
  assert.equal(fs.readFileSync(target.FLAGS_AUDIT, 'utf8'), 'true|true|true|true|fixture-token')
  assert.equal(target.DOTENVX_ARMOR_TOKEN, undefined)
  assert.equal(fs.readFileSync(path.join(cwd, '.env'), 'utf8'), 'HELLO=unrelated-file\n')
})

test('strict decryption failures do not inject unrelated plaintext values', t => {
  const cwd = fixture(t, { '.env': `DOTENV_PUBLIC_KEY=${classic.publicKey}\nHELLO=${classic.ciphertext}\nOTHER=plaintext\n` })
  const target = {}
  assert.throws(() => sdk.config(options(cwd, { strict: true, processEnv: target, logLevel: 'silent' })), error => typeof error.code === 'string')
  assert.deepEqual(target, {})
  for (const get of [sdk.get, sdk.getSync]) {
    assert.throws(() => get('HELLO', options(cwd, { strict: true, logLevel: 'silent' })), error => typeof error.code === 'string')
  }
})

test('formatted output rejects invalid variable names and safely quotes shell substitutions', { skip: process.platform === 'win32' }, t => {
  const cwd = fixture(t, { '.env': "DANGER='$(touch marker)'\n" })
  const formatted = sdk.getSync(undefined, options(cwd, { format: 'eval-export' }))
  const result = spawnSync('sh', ['-c', `${formatted}\nprintf '%s' "$DANGER"`], { cwd, encoding: 'utf8' })
  assert.equal(result.status, 0, result.stderr)
  assert.equal(result.stdout, '$(touch marker)')
  assert.equal(fs.existsSync(path.join(cwd, 'marker')), false)
  assert.throws(() => sdk.getSync(undefined, options(cwd, { envs: [{ type: 'env', value: 'BAD-NAME=value' }], format: 'eval-export' })), /invalid shell variable name/)
  assert.throws(() => sdk.getSync(undefined, options(cwd, { envs: [], format: 'invalid' })), /format/)
})

test('the SDK reports invalid options rather than silently guessing', () => {
  assert.throws(() => sdk.config({ encoding: 'latin1' }), /UTF-8/)
  assert.throws(() => sdk.parse(42), /string or Buffer/)
  assert.throws(() => sdk.config({ envs: [{ type: 'unknown' }] }), /envs/)
})

test('ML-KEM envelopes decrypt through the shared native loader', t => {
  const v = require('./fixtures/mlkem768.json')
  const cwd = fixture(t, { '.env': `DOTENV_PUBLIC_KEY=${v.publicKey}\nHELLO=${v.ciphertext}\n`, '.env.keys': `DOTENV_PRIVATE_KEY=${v.privateKey}\n` })
  const target = {}
  assert.equal(sdk.config(options(cwd, { processEnv: target, strict: true })).parsed.HELLO, v.plaintext)
  assert.equal(target.DOTENV_PRIVATE_KEY, undefined)
})
