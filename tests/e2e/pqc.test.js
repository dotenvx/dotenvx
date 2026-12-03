const t = require('tap')
const fs = require('fs')
const os = require('os')
const path = require('path')
const { which, dotenv } = require('@dotenvx/tooling')
const { spawnSync } = require('child_process')
const { keypair: legacyPrimitivesKeypair, encrypt: legacyPrimitivesEncrypt } = require('@dotenvx/primitives')

const {
  isPqcPublicKey,
  isPqcPrivateKey,
  isPqcCiphertext,
  isLegacyPublicKey,
  isLegacyPrivateKey,
  keypair,
  encrypt
} = require('../../src/lib/helpers/cryptography/crypto')

let tempDir = ''
const osTempDir = fs.realpathSync(os.tmpdir())
const originalDir = process.cwd()

const node = path.resolve(which.sync('node'))
const cliPath = path.join(originalDir, 'src/cli/dotenvx.js')

function stripArmorStatus (output) {
  return output
    .split('\n')
    .filter(line => !line.match(/^\[dotenvx@.+\] ⛨ (armor): (on|off)$/))
    .join('\n')
}

function runCli (args, extraEnv = {}) {
  const result = spawnSync(node, [cliPath, ...args], {
    cwd: tempDir,
    env: { ...process.env, ...extraEnv },
    encoding: 'utf8'
  })
  return {
    status: result.status,
    stdout: stripArmorStatus((result.stdout || '').trim()),
    stderr: (result.stderr || '').trim()
  }
}

t.beforeEach(() => {
  process.env = { ...process.env, CI: 'true', DOTENVX_NO_ARMOR: 'true', DOTENVX_NO_NATIVE: 'true' }
  tempDir = fs.mkdtempSync(path.join(osTempDir, 'dotenvx-pqc-e2e-'))
  process.chdir(tempDir)
})

t.afterEach(() => {
  process.chdir(originalDir)
  fs.rmSync(tempDir, { recursive: true, force: true })
})

t.test('default encrypt -> get -> run -> keypair -> decrypt uses PQC X-Wing', ct => {
  fs.writeFileSync('.env', 'HELLO=World\nSECRET="multi\\nline"\nREF="$HELLO-end"\n')

  const encRes = runCli(['encrypt'])
  ct.equal(encRes.status, 0, encRes.stderr)
  ct.match(encRes.stderr, /^◈ encrypted \.env \([0-9A-F]{3} [0-9A-F]{3}\) via \.env\.keys/)

  const parsedEnv = dotenv.parse(fs.readFileSync('.env', 'utf8'))
  const parsedKeys = dotenv.parse(fs.readFileSync('.env.keys', 'utf8'))

  ct.ok(isPqcPublicKey(parsedEnv.DOTENV_PUBLIC_KEY), 'DOTENV_PUBLIC_KEY is PQC X-Wing')
  ct.ok(isPqcPrivateKey(parsedKeys.DOTENV_PRIVATE_KEY), 'DOTENV_PRIVATE_KEY is PQC X-Wing')
  ct.ok(isPqcCiphertext(parsedEnv.HELLO), 'HELLO uses encrypted:pqc1:')
  ct.ok(isPqcCiphertext(parsedEnv.SECRET), 'SECRET uses encrypted:pqc1:')

  ct.equal(runCli(['get', 'HELLO']).stdout, 'World')
  ct.equal(runCli(['get', 'SECRET']).stdout, 'multi\nline')
  ct.equal(runCli(['get', 'REF']).stdout, 'World-end')

  const runRes = runCli(['run', '--quiet', '--', node, '-e', 'process.stdout.write(process.env.HELLO + ":" + process.env.REF)'])
  ct.equal(runRes.status, 0, runRes.stderr)
  ct.equal(runRes.stdout, 'World:World-end')

  const kpRes = runCli(['keypair'])
  ct.equal(kpRes.status, 0, kpRes.stderr)
  const kpJson = JSON.parse(kpRes.stdout)
  ct.equal(kpJson.DOTENV_PUBLIC_KEY, parsedEnv.DOTENV_PUBLIC_KEY)
  ct.equal(kpJson.DOTENV_PRIVATE_KEY, parsedKeys.DOTENV_PRIVATE_KEY)
  ct.equal(kpJson.DOTENV_KEY_CUSTODY, '.env.keys')

  const decRes = runCli(['decrypt'])
  ct.equal(decRes.status, 0, decRes.stderr)
  const afterDecrypt = dotenv.parse(fs.readFileSync('.env', 'utf8'))
  ct.equal(afterDecrypt.HELLO, 'World')
  ct.equal(afterDecrypt.SECRET, 'multi\nline')

  ct.end()
})

t.test('set defaults to PQC, is idempotent, and supports expansion', ct => {
  ct.equal(runCli(['set', 'API_KEY', 's3cr3t']).status, 0)
  ct.equal(runCli(['set', 'EXPANDED', '$API_KEY-ok', '--plain']).status, 0)

  const envBefore = fs.readFileSync('.env', 'utf8')
  const parsedEnv = dotenv.parse(envBefore)
  const parsedKeys = dotenv.parse(fs.readFileSync('.env.keys', 'utf8'))

  ct.ok(isPqcPublicKey(parsedEnv.DOTENV_PUBLIC_KEY))
  ct.ok(isPqcPrivateKey(parsedKeys.DOTENV_PRIVATE_KEY))
  ct.ok(isPqcCiphertext(parsedEnv.API_KEY))
  ct.equal(parsedEnv.EXPANDED, '$API_KEY-ok')
  ct.equal(runCli(['get', 'API_KEY']).stdout, 's3cr3t')
  ct.equal(runCli(['get', 'EXPANDED']).stdout, 's3cr3t-ok')

  // Re-setting same value should be a no-op (preserve existing ciphertext)
  const again = runCli(['set', 'API_KEY', 's3cr3t'])
  ct.equal(again.status, 0)
  ct.equal(fs.readFileSync('.env', 'utf8'), envBefore)

  ct.end()
})

t.test('encrypt --with accepts PQC public key and rejects invalid public key', ct => {
  const kp = keypair()
  fs.writeFileSync('.env', 'TOKEN=abc123\n')

  const okRes = runCli(['encrypt', '--with', kp.publicKey])
  ct.equal(okRes.status, 0, okRes.stderr)
  ct.equal(fs.existsSync('.env.keys'), false)

  const parsedEnv = dotenv.parse(fs.readFileSync('.env', 'utf8'))
  ct.equal(parsedEnv.DOTENV_PUBLIC_KEY, kp.publicKey)
  ct.ok(isPqcCiphertext(parsedEnv.TOKEN))

  const getRes = runCli(['get', 'TOKEN'], { DOTENV_PRIVATE_KEY: kp.privateKey })
  ct.equal(getRes.status, 0, getRes.stderr)
  ct.equal(getRes.stdout, 'abc123')

  fs.writeFileSync('.env.bad', 'TOKEN=abc\n')
  const badRes = runCli(['encrypt', '-f', '.env.bad', '--with', '05' + 'ff'.repeat(1216)])
  ct.not(badRes.status, 0)
  ct.match(badRes.stderr, /INVALID_PUBLIC_KEY/)

  ct.end()
})

t.test('encrypt --legacy and --classic produce legacy secp256k1 keys', ct => {
  fs.writeFileSync('.env.leg', 'A=1\n')
  const legRes = runCli(['encrypt', '-f', '.env.leg', '--legacy'])
  ct.equal(legRes.status, 0, legRes.stderr)

  const legEnv = dotenv.parse(fs.readFileSync('.env.leg', 'utf8'))
  const legKeys = dotenv.parse(fs.readFileSync('.env.keys', 'utf8'))
  ct.ok(isLegacyPublicKey(legEnv.DOTENV_PUBLIC_KEY_LEG))
  ct.ok(isLegacyPrivateKey(legKeys.DOTENV_PRIVATE_KEY_LEG))
  ct.equal(isPqcCiphertext(legEnv.A), false)
  ct.equal(runCli(['get', 'A', '-f', '.env.leg']).stdout, '1')

  fs.writeFileSync('.env.cls', 'B=2\n')
  const clsRes = runCli(['encrypt', '-f', '.env.cls', '--classic'])
  ct.equal(clsRes.status, 0, clsRes.stderr)
  const clsEnv = dotenv.parse(fs.readFileSync('.env.cls', 'utf8'))
  ct.ok(isLegacyPublicKey(clsEnv.DOTENV_PUBLIC_KEY_CLS))
  ct.equal(runCli(['get', 'B', '-f', '.env.cls']).stdout, '2')

  ct.end()
})

t.test('existing legacy secp256k1 .env files keep full backward compatibility', ct => {
  const leg = legacyPrimitivesKeypair()
  const legCt = legacyPrimitivesEncrypt(leg.publicKey, 'old-secret')
  fs.writeFileSync('.env', `DOTENV_PUBLIC_KEY="${leg.publicKey}"\nOLD="${legCt}"\n`)
  fs.writeFileSync('.env.keys', `DOTENV_PRIVATE_KEY="${leg.privateKey}"\n`)

  ct.equal(runCli(['get', 'OLD']).stdout, 'old-secret')
  ct.equal(runCli(['run', '--quiet', '--', node, '-e', 'process.stdout.write(process.env.OLD)']).stdout, 'old-secret')

  // Adding a key with set preserves the legacy key on an existing legacy file
  ct.equal(runCli(['set', 'NEW', 'new-secret']).status, 0)
  const updated = dotenv.parse(fs.readFileSync('.env', 'utf8'))
  ct.equal(updated.DOTENV_PUBLIC_KEY, leg.publicKey)
  ct.equal(isPqcCiphertext(updated.NEW), false)
  ct.equal(runCli(['get', 'NEW']).stdout, 'new-secret')

  const kpJson = JSON.parse(runCli(['keypair']).stdout)
  ct.equal(kpJson.DOTENV_PUBLIC_KEY, leg.publicKey)
  ct.equal(kpJson.DOTENV_PRIVATE_KEY, leg.privateKey)

  ct.equal(runCli(['decrypt']).status, 0)
  const decrypted = dotenv.parse(fs.readFileSync('.env', 'utf8'))
  ct.equal(decrypted.OLD, 'old-secret')
  ct.equal(decrypted.NEW, 'new-secret')

  ct.end()
})

t.test('DOTENV_PRIVATE_KEY env var, custom -fk, and mixed/rotated keys work', ct => {
  const pqc1 = keypair()
  const pqc2 = keypair()
  const leg = legacyPrimitivesKeypair()

  const ct1 = encrypt(pqc1.publicKey, 'v1')
  const ct2 = encrypt(pqc2.publicKey, 'v2')
  const ctLeg = legacyPrimitivesEncrypt(leg.publicKey, 'v3')

  fs.writeFileSync('.env', `DOTENV_PUBLIC_KEY="${pqc2.publicKey}"\nK1="${ct1}"\nK2="${ct2}"\nK3="${ctLeg}"\n`)

  const rotatedKeys = `${leg.privateKey},${pqc1.privateKey},${pqc2.privateKey}`
  const envRes = runCli(['get'], { DOTENV_PRIVATE_KEY: rotatedKeys })
  ct.equal(envRes.status, 0, envRes.stderr)
  const parsed = JSON.parse(envRes.stdout)
  ct.equal(parsed.K1, 'v1')
  ct.equal(parsed.K2, 'v2')
  ct.equal(parsed.K3, 'v3')

  const kpEnvRes = JSON.parse(runCli(['keypair'], { DOTENV_PRIVATE_KEY: rotatedKeys }).stdout)
  ct.equal(kpEnvRes.DOTENV_KEY_CUSTODY, 'environment')
  ct.equal(kpEnvRes.DOTENV_PRIVATE_KEY, pqc2.privateKey)

  // Custom -fk path
  fs.writeFileSync('custom.keys', `DOTENV_PRIVATE_KEY="${rotatedKeys}"\n`)
  const fkRes = runCli(['get', 'K1', '-fk', 'custom.keys'])
  ct.equal(fkRes.status, 0, fkRes.stderr)
  ct.equal(fkRes.stdout, 'v1')

  ct.end()
})

t.test('primitives keypair and derive support PQC default and --legacy', ct => {
  const kpRes = runCli(['primitives', 'keypair'])
  ct.equal(kpRes.status, 0, kpRes.stderr)
  const pqcKp = JSON.parse(kpRes.stdout)
  ct.ok(isPqcPublicKey(pqcKp.publicKey))
  ct.ok(isPqcPrivateKey(pqcKp.privateKey))

  const restored = JSON.parse(runCli(['primitives', 'keypair', '--privateKey', pqcKp.privateKey]).stdout)
  ct.same(restored, pqcKp)

  const derived = runCli(['primitives', 'derive', '--privateKeyHex', pqcKp.privateKey])
  ct.equal(derived.status, 0, derived.stderr)
  ct.equal(derived.stdout, pqcKp.publicKey)

  const legKp = JSON.parse(runCli(['primitives', 'keypair', '--legacy']).stdout)
  ct.ok(isLegacyPublicKey(legKp.publicKey))
  ct.ok(isLegacyPrivateKey(legKp.privateKey))
  ct.equal(runCli(['primitives', 'derive', '--privateKeyHex', legKp.privateKey]).stdout, legKp.publicKey)

  ct.end()
})

t.test('tampered PQC ciphertext and wrong private key fail with non-zero exit', ct => {
  fs.writeFileSync('.env', 'SECRET=topsecret\n')
  ct.equal(runCli(['encrypt']).status, 0)

  const wrongKp = keypair()
  fs.unlinkSync('.env.keys')

  const wrongRes = runCli(['get', 'SECRET'], { DOTENV_PRIVATE_KEY: wrongKp.privateKey })
  ct.not(wrongRes.status, 0)
  ct.match(wrongRes.stderr, /DECRYPTION_FAILED/)

  // Tamper 1 bit in .env ciphertext with the right key present
  const validKp = keypair()
  const validCt = encrypt(validKp.publicKey, 'topsecret')
  const raw = Buffer.from(validCt.slice('encrypted:pqc1:'.length), 'base64')
  raw[1140] ^= 0x01
  const tamperedCt = 'encrypted:pqc1:' + raw.toString('base64')
  fs.writeFileSync('.env', `DOTENV_PUBLIC_KEY="${validKp.publicKey}"\nSECRET="${tamperedCt}"\n`)

  const tamperRes = runCli(['get', 'SECRET'], { DOTENV_PRIVATE_KEY: validKp.privateKey })
  ct.not(tamperRes.status, 0)
  ct.match(tamperRes.stderr, /DECRYPTION_FAILED/)

  ct.end()
})

t.test('programmatic JS API supports PQC and legacy .env files', async ct => {
  const dotenvx = require('../../src/lib/main')

  await dotenvx.set('JS_SECRET', 'hello-pqc', { quiet: true, noArmor: true, noNative: true })
  const envData = dotenv.parse(fs.readFileSync('.env', 'utf8'))
  ct.ok(isPqcPublicKey(envData.DOTENV_PUBLIC_KEY))
  ct.ok(isPqcCiphertext(envData.JS_SECRET))

  ct.equal(await dotenvx.get('JS_SECRET', { quiet: true, noArmor: true, noNative: true }), 'hello-pqc')
  ct.equal(dotenvx.getSync('JS_SECRET', { quiet: true, noArmor: true, noNative: true }), 'hello-pqc')

  const targetEnv = {}
  const cfg = dotenvx.config({ processEnv: targetEnv, quiet: true, noArmor: true, noNative: true })
  ct.equal(cfg.error, undefined)
  ct.equal(targetEnv.JS_SECRET, 'hello-pqc')

  const privKey = dotenv.parse(fs.readFileSync('.env.keys', 'utf8')).DOTENV_PRIVATE_KEY
  const parsed = dotenvx.parse(fs.readFileSync('.env', 'utf8'), { privateKey: privKey, processEnv: {} })
  ct.equal(parsed.JS_SECRET, 'hello-pqc')

  // Programmatic legacy opt-out
  await dotenvx.set('LEG_SECRET', 'hello-legacy', { path: '.env.leg', legacy: true, quiet: true, noArmor: true, noNative: true })
  const legEnvData = dotenv.parse(fs.readFileSync('.env.leg', 'utf8'))
  ct.ok(isLegacyPublicKey(legEnvData.DOTENV_PUBLIC_KEY_LEG))
  ct.equal(dotenvx.getSync('LEG_SECRET', { path: '.env.leg', quiet: true, noArmor: true, noNative: true }), 'hello-legacy')

  ct.end()
})
