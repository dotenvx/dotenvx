const t = require('tap')
const {
  PQC_KEY_PREFIX,
  PQC_PUBLIC_KEY_HEX_LEN,
  PQC_PRIVATE_KEY_HEX_LEN,
  PQC_CIPHERTEXT_VERSION,
  PQC_FULL_PREFIX,
  isPqcPublicKey,
  isPqcPrivateKey,
  isPqcCiphertext,
  keypairPqc,
  derivePqc,
  encryptPqc,
  decryptPqc
} = require('../../../../src/lib/helpers/cryptography/pqc')

function flipBitInCiphertext (encryptedValue, byteOffset) {
  const b64 = encryptedValue.slice(PQC_FULL_PREFIX.length)
  const buf = Buffer.from(b64, 'base64')
  buf[byteOffset] ^= 0x01
  return `${PQC_FULL_PREFIX}${buf.toString('base64')}`
}

t.test('keypairPqc generates valid unique X-Wing keypairs', ct => {
  const kp1 = keypairPqc()
  const kp2 = keypairPqc()

  ct.equal(kp1.publicKey.length, PQC_PUBLIC_KEY_HEX_LEN)
  ct.equal(kp1.privateKey.length, PQC_PRIVATE_KEY_HEX_LEN)
  ct.ok(kp1.publicKey.startsWith(PQC_KEY_PREFIX))
  ct.ok(kp1.privateKey.startsWith(PQC_KEY_PREFIX))
  ct.ok(isPqcPublicKey(kp1.publicKey))
  ct.ok(isPqcPrivateKey(kp1.privateKey))
  ct.not(kp1.privateKey, kp2.privateKey)
  ct.not(kp1.publicKey, kp2.publicKey)

  ct.end()
})

t.test('derivePqc and keypairPqc restore deterministically', ct => {
  const kp = keypairPqc()

  ct.equal(derivePqc(kp.privateKey), kp.publicKey)
  ct.equal(derivePqc(kp.privateKey.toUpperCase()), kp.publicKey)
  ct.same(keypairPqc(kp.privateKey), kp)
  ct.same(keypairPqc(kp.privateKey.toUpperCase()), kp)

  ct.end()
})

t.test('key and ciphertext predicates validate formats strictly', ct => {
  const kp = keypairPqc()
  const ctVal = encryptPqc(kp.publicKey, 'secret')
  const ctNoPrefix = encryptPqc(kp.publicKey, 'secret', { prefix: false })

  ct.equal(isPqcPublicKey('02' + 'ab'.repeat(32)), false)
  ct.equal(isPqcPublicKey('05' + 'zz'.repeat(1216)), false)
  ct.equal(isPqcPublicKey(null), false)
  ct.equal(isPqcPrivateKey('ab'.repeat(32)), false)
  ct.equal(isPqcPrivateKey('05' + 'zz'.repeat(32)), false)
  ct.equal(isPqcPrivateKey(undefined), false)

  ct.equal(isPqcCiphertext(ctVal), true)
  ct.equal(isPqcCiphertext(ctNoPrefix), false)
  ct.equal(isPqcCiphertext(ctNoPrefix, { prefix: false }), true)
  ct.equal(isPqcCiphertext(`${PQC_CIPHERTEXT_VERSION}abc`, { prefix: false }), true)
  ct.equal(isPqcCiphertext('encrypted:classicalbase64'), false)

  ct.end()
})

t.test('encryptPqc and decryptPqc roundtrip edge-case plaintexts', ct => {
  const kp = keypairPqc()
  const cases = [
    'Hello World',
    '',
    'line1\nline2\nline3',
    '🔐🚀 post-quantum 日本語',
    'literal $VAR and $(echo hi) # with comment',
    'quotes "double" and \'single\' and \\backslash',
    'A'.repeat(20000)
  ]

  for (const plain of cases) {
    const encrypted = encryptPqc(kp.publicKey, plain)
    ct.ok(encrypted.startsWith(PQC_FULL_PREFIX))
    ct.equal(decryptPqc(kp.privateKey, encrypted), plain)
  }

  ct.end()
})

t.test('encryptPqc is randomized (distinct ciphertexts for same plaintext)', ct => {
  const kp = keypairPqc()
  const c1 = encryptPqc(kp.publicKey, 'identical')
  const c2 = encryptPqc(kp.publicKey, 'identical')

  ct.not(c1, c2)
  ct.equal(decryptPqc(kp.privateKey, c1), 'identical')
  ct.equal(decryptPqc(kp.privateKey, c2), 'identical')

  ct.end()
})

t.test('encryptPqc and decryptPqc support { prefix: false }', ct => {
  const kp = keypairPqc()
  const encrypted = encryptPqc(kp.publicKey, 'device-secret', { prefix: false })

  ct.ok(encrypted.startsWith(PQC_CIPHERTEXT_VERSION))
  ct.notOk(encrypted.startsWith('encrypted:'))
  ct.equal(decryptPqc(kp.privateKey, encrypted, { prefix: false }), 'device-secret')

  ct.end()
})

t.test('decryptPqc passes through non-encrypted strings when prefix is enabled', ct => {
  const kp = keypairPqc()
  ct.equal(decryptPqc(kp.privateKey, 'plain-value'), 'plain-value')
  ct.equal(decryptPqc('', 'plain-value'), 'plain-value')

  ct.end()
})

t.test('decryptPqc detects single-bit tampering across KEM, IV, tag, and ciphertext', ct => {
  const kp = keypairPqc()
  const encrypted = encryptPqc(kp.publicKey, 'tamper-check-secret')

  const offsets = [
    0, // ML-KEM ciphertext start
    500, // ML-KEM ciphertext middle
    1100, // X25519 ephemeral public key in X-Wing ciphertext
    1125, // AES-GCM IV (bound via HKDF salt)
    1140, // AES-GCM auth tag
    1150 // AES-GCM ciphertext payload
  ]

  for (const offset of offsets) {
    const tampered = flipBitInCiphertext(encrypted, offset)
    ct.throws(
      () => decryptPqc(kp.privateKey, tampered),
      { code: 'WRONG_PRIVATE_KEY' },
      `bit flip at byte ${offset} must fail authentication`
    )
  }

  ct.end()
})

t.test('pqc error codes match dotenvx contract', ct => {
  const kp1 = keypairPqc()
  const kp2 = keypairPqc()
  const validCt = encryptPqc(kp1.publicKey, 'secret')

  for (const missing of ['', null, undefined]) {
    ct.throws(() => decryptPqc(missing, validCt), { code: 'MISSING_PRIVATE_KEY' })
  }

  for (const badPriv of ['invalid', '05' + 'zz'.repeat(32), 'ab'.repeat(32)]) {
    ct.throws(() => decryptPqc(badPriv, validCt), { code: 'INVALID_PRIVATE_KEY' })
    ct.throws(() => derivePqc(badPriv), { code: 'INVALID_PRIVATE_KEY' })
    ct.throws(() => keypairPqc(badPriv), { code: 'INVALID_PRIVATE_KEY' })
  }

  ct.throws(() => decryptPqc(kp2.privateKey, validCt), { code: 'WRONG_PRIVATE_KEY' })

  for (const malformed of [
    'encrypted:pqc2:AAAA',
    'encrypted:pqc1:not-valid-base64!!!',
    'encrypted:pqc1:AAA',
    'encrypted:pqc1:' + Buffer.alloc(100).toString('base64')
  ]) {
    ct.throws(() => decryptPqc(kp1.privateKey, malformed), { code: 'MALFORMED_ENCRYPTED_DATA' })
  }

  for (const badPub of ['invalid', '02' + 'ab'.repeat(32), '05' + 'ff'.repeat(1216)]) {
    ct.throws(() => encryptPqc(badPub, 'secret'), { code: 'INVALID_PUBLIC_KEY' })
  }

  ct.end()
})
