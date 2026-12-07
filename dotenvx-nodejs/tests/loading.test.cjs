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

test('missing files return structured errors, strict loading throws before injection, and ignores are honored', t => {
  const cwd = fixture(t, { '.env': 'HELLO=World\n' })
  const result = sdk.config(options(cwd, { path: 'missing.env', logLevel: 'silent' }))
  assert.equal(result.error.code, 'MISSING_ENV_FILE')
  const target = {}
  assert.throws(() => sdk.config(options(cwd, { path: ['.env', 'missing.env'], strict: true, processEnv: target, logLevel: 'silent' })), error => error.code === 'MISSING_ENV_FILE')
  assert.deepEqual(target, {})
  assert.equal(sdk.config(options(cwd, { path: 'missing.env', strict: true, ignore: ['MISSING_ENV_FILE'], logLevel: 'silent' })).error, undefined)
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

