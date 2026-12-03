const t = require('tap')
const fs = require('fs')
const os = require('os')
const path = require('path')

const {
  isLegacyPublicKey,
  isLegacyPrivateKey,
  isValidPublicKey,
  isPqcPublicKey,
  isPqcPrivateKey,
  keypair,
  derive,
  encrypt,
  decrypt
} = require('../../../../src/lib/helpers/cryptography/crypto')
const decryptKeyValue = require('../../../../src/lib/helpers/cryptography/decryptKeyValue')
const { fileKeys, pqcKeyring, pqcKeyringSync } = require('../../../../src/lib/helpers/cryptography/pqcKeyring')
const { parse, parseSync, parsearrays, parsearraysSync } = require('../../../../src/lib/helpers/cryptography/pqcParse')

t.test('keypair defaults to PQC X-Wing and supports { legacy: true }', ct => {
  const pqcKp = keypair()
  const legacyKp = keypair(undefined, { legacy: true })

  ct.ok(isPqcPublicKey(pqcKp.publicKey))
  ct.ok(isPqcPrivateKey(pqcKp.privateKey))
  ct.ok(isValidPublicKey(pqcKp.publicKey))

  ct.ok(isLegacyPublicKey(legacyKp.publicKey))
  ct.ok(isLegacyPrivateKey(legacyKp.privateKey))
  ct.ok(isValidPublicKey(legacyKp.publicKey))
  ct.equal(isPqcPublicKey(legacyKp.publicKey), false)

  ct.end()
})

t.test('keypair, derive, encrypt, and decrypt auto-detect PQC and legacy keys', ct => {
  const pqcKp = keypair()
  const legacyKp = keypair(undefined, { legacy: true })

  ct.same(keypair(pqcKp.privateKey), pqcKp)
  ct.same(keypair(legacyKp.privateKey), legacyKp)
  ct.equal(derive(pqcKp.privateKey), pqcKp.publicKey)
  ct.equal(derive(legacyKp.privateKey), legacyKp.publicKey)

  const pqcCt = encrypt(pqcKp.publicKey, 'pqc-secret')
  const legacyCt = encrypt(legacyKp.publicKey, 'legacy-secret')

  ct.equal(decrypt(pqcKp.privateKey, pqcCt), 'pqc-secret')
  ct.equal(decrypt(legacyKp.privateKey, legacyCt), 'legacy-secret')

  // Cross-scheme decryption fails with WRONG_PRIVATE_KEY
  ct.throws(() => decrypt(legacyKp.privateKey, pqcCt), { code: 'WRONG_PRIVATE_KEY' })
  ct.throws(() => decrypt(pqcKp.privateKey, legacyCt), { code: 'WRONG_PRIVATE_KEY' })
  ct.throws(() => decrypt('', pqcCt), { code: 'MISSING_PRIVATE_KEY' })
  ct.throws(() => decrypt('not-a-key', pqcCt), { code: 'INVALID_PRIVATE_KEY' })

  ct.end()
})

t.test('decryptKeyValue supports PQC, legacy, and mixed comma-separated keys', ct => {
  const pqc1 = keypair()
  const pqc2 = keypair()
  const legacy = keypair(undefined, { legacy: true })

  const pqcCt = encrypt(pqc2.publicKey, 'rotated-pqc')
  const legacyCt = encrypt(legacy.publicKey, 'rotated-legacy')
  const mixedKeys = `${legacy.privateKey},${pqc1.privateKey},${pqc2.privateKey}`

  ct.equal(decryptKeyValue('SECRET', pqcCt, 'DOTENV_PRIVATE_KEY', mixedKeys), 'rotated-pqc')
  ct.equal(decryptKeyValue('LEGACY', legacyCt, 'DOTENV_PRIVATE_KEY', mixedKeys), 'rotated-legacy')

  ct.throws(
    () => decryptKeyValue('SECRET', pqcCt, 'DOTENV_PRIVATE_KEY', legacy.privateKey),
    { code: 'WRONG_PRIVATE_KEY' }
  )
  ct.throws(
    () => decryptKeyValue('SECRET', 'encrypted:pqc1:bad!!!', 'DOTENV_PRIVATE_KEY', pqc1.privateKey),
    { code: 'MALFORMED_ENCRYPTED_DATA' }
  )

  ct.end()
})

t.test('pqcKeyring and fileKeys resolve PQC and legacy keys from env and .env.keys', async ct => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'dotenvx-pqc-ring-'))
  ct.teardown(() => fs.rmSync(dir, { recursive: true, force: true }))

  const pqcKp = keypair()
  const legacyKp = keypair(undefined, { legacy: true })
  const keysPath = path.join(dir, '.env.keys')
  fs.writeFileSync(
    keysPath,
    `DOTENV_PRIVATE_KEY=${pqcKp.privateKey}\nDOTENV_PRIVATE_KEY_DEV=${legacyKp.privateKey}\n`
  )

  const fk = fileKeys({ fk: keysPath })
  ct.same(fk.getSync(pqcKp.publicKey), { [pqcKp.publicKey]: pqcKp.privateKey })
  ct.same(await fk.get(pqcKp.publicKey), { [pqcKp.publicKey]: pqcKp.privateKey })
  ct.same(fk.getSync(legacyKp.publicKey), { [legacyKp.publicKey]: legacyKp.privateKey })
  ct.same(await fk.get('05' + '00'.repeat(1216)), {})

  const syncRing = pqcKeyringSync({ processEnv: {}, fk: keysPath })
  ct.equal(syncRing[pqcKp.publicKey], pqcKp.privateKey)
  ct.equal(syncRing[legacyKp.publicKey], legacyKp.privateKey)

  const asyncRing = await pqcKeyring({
    processEnv: { DOTENV_PRIVATE_KEY: pqcKp.privateKey },
    fk: []
  })
  ct.equal(asyncRing[pqcKp.publicKey], pqcKp.privateKey)

  ct.end()
})

t.test('pqcParse handles PQC, mixed values, ik/ek filters, duplicates, and error propagation', async ct => {
  const kp1 = keypair()
  const kp2 = keypair()
  const legacyKp = keypair(undefined, { legacy: true })

  const secretCt = encrypt(kp1.publicKey, 'alpha-secret')
  const secondCt = encrypt(kp2.publicKey, 'beta-secret')
  const legacyCt = encrypt(legacyKp.publicKey, 'legacy-val')
  const commentCt = encrypt(kp1.publicKey, 'value # with hash')

  const src = [
    `DOTENV_PUBLIC_KEY="${kp1.publicKey}"`,
    `SECRET="${secretCt}"`,
    'EXPANDED="$SECRET-expanded"',
    `HASH_VAL="${commentCt}"`,
    `DUP="${secretCt}"`,
    `DUP="${secondCt}"`,
    `LEGACY="${legacyCt}"`,
    ''
  ].join('\n')

  const processEnv = {
    DOTENV_PRIVATE_KEY: `${kp1.privateKey},${kp2.privateKey},${legacyKp.privateKey}`
  }

  const syncRes = parseSync(src, { processEnv, fk: [] })
  ct.equal(syncRes.parsed.SECRET, 'alpha-secret')
  ct.equal(syncRes.parsed.EXPANDED, 'alpha-secret-expanded')
  ct.equal(syncRes.parsed.HASH_VAL, 'value # with hash')
  ct.equal(syncRes.parsed.DUP, 'beta-secret')
  ct.equal(syncRes.parsed.LEGACY, 'legacy-val')
  ct.same(syncRes.errors, [])

  const asyncRes = await parse(src, { processEnv, fk: [] })
  ct.same(asyncRes.parsed, syncRes.parsed)
  ct.same(asyncRes.errors, [])

  const arrSync = parsearraysSync(src, { processEnv, fk: [] })
  ct.same(arrSync.parsed.DUP, ['alpha-secret', 'beta-secret'])

  const arrAsync = await parsearrays(src, { processEnv, fk: [] })
  ct.same(arrAsync.parsed.DUP, ['alpha-secret', 'beta-secret'])

  // Excluded keys remain encrypted without error
  const ekRes = parseSync(src, { processEnv, fk: [], ek: ['SECRET', 'DUP', 'HASH_VAL', 'LEGACY'] })
  ct.equal(ekRes.parsed.SECRET, secretCt)
  ct.same(ekRes.errors, [])

  // Missing private key preserves ciphertext and emits DECRYPTION_FAILED
  const missingRes = parseSync(`DOTENV_PUBLIC_KEY="${kp1.publicKey}"\nSECRET="${secretCt}"\n`, { processEnv: {}, fk: [] })
  ct.equal(missingRes.parsed.SECRET, secretCt)
  ct.equal(missingRes.errors[0].code, 'DECRYPTION_FAILED')

  ct.end()
})
