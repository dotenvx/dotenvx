const crypto = require('crypto')
const { ml_kem768_x25519: xwing } = require('@noble/post-quantum/hybrid.js')

const PQC_KEY_PREFIX = '05'
const PQC_PUBLIC_KEY_BYTES = xwing.lengths.publicKey // 1216 bytes (ML-KEM-768 1184B + X25519 32B)
const PQC_SECRET_KEY_BYTES = xwing.lengths.secretKey // 32-byte X-Wing seed
const PQC_KEM_CIPHERTEXT_BYTES = xwing.lengths.cipherText // 1120 bytes (ML-KEM-768 1088B + X25519 32B)
const PQC_PUBLIC_KEY_HEX_LEN = PQC_KEY_PREFIX.length + (PQC_PUBLIC_KEY_BYTES * 2) // 2434
const PQC_PRIVATE_KEY_HEX_LEN = PQC_KEY_PREFIX.length + (PQC_SECRET_KEY_BYTES * 2) // 66

const ENCRYPTED_PREFIX = 'encrypted:'
const PQC_CIPHERTEXT_VERSION = 'pqc1:'
const PQC_FULL_PREFIX = `${ENCRYPTED_PREFIX}${PQC_CIPHERTEXT_VERSION}`

const AAD_DOMAIN = Buffer.from('dotenvx-pqc1-xwing-aes256gcm')
const IV_LEN = 12
const TAG_LEN = 16
const AES_KEY_LEN = 32
const MIN_PAYLOAD_LEN = PQC_KEM_CIPHERTEXT_BYTES + IV_LEN + TAG_LEN

const PQC_PUBLIC_KEY_REGEX = new RegExp(`^${PQC_KEY_PREFIX}[0-9a-f]{${PQC_PUBLIC_KEY_BYTES * 2}}$`, 'i')
const PQC_PRIVATE_KEY_REGEX = new RegExp(`^${PQC_KEY_PREFIX}[0-9a-f]{${PQC_SECRET_KEY_BYTES * 2}}$`, 'i')
const STRICT_BASE64_REGEX = /^[A-Za-z0-9+/]+={0,2}$/

function codedError (code, message) {
  const err = new Error(`[${code}] ${message}`)
  err.code = code
  return err
}

function isPqcPublicKey (value) {
  return typeof value === 'string' && value.length === PQC_PUBLIC_KEY_HEX_LEN && PQC_PUBLIC_KEY_REGEX.test(value)
}

function isPqcPrivateKey (value) {
  return typeof value === 'string' && value.length === PQC_PRIVATE_KEY_HEX_LEN && PQC_PRIVATE_KEY_REGEX.test(value)
}

function isPqcCiphertext (value, { prefix = true } = {}) {
  if (typeof value !== 'string') return false
  return prefix ? value.startsWith(PQC_FULL_PREFIX) : value.startsWith(PQC_CIPHERTEXT_VERSION)
}

function extractSeed (privateKey) {
  if (!isPqcPrivateKey(privateKey)) {
    throw codedError('INVALID_PRIVATE_KEY', 'could not decrypt using private key')
  }
  return Buffer.from(privateKey.slice(PQC_KEY_PREFIX.length), 'hex')
}

function extractPublicKey (publicKey) {
  if (!isPqcPublicKey(publicKey)) {
    throw codedError('INVALID_PUBLIC_KEY', 'invalid post-quantum public key')
  }
  return Buffer.from(publicKey.slice(PQC_KEY_PREFIX.length), 'hex')
}

function derivePqc (privateKey) {
  const seed = extractSeed(privateKey)
  try {
    const publicKeyBytes = xwing.getPublicKey(seed)
    return `${PQC_KEY_PREFIX}${Buffer.from(publicKeyBytes).toString('hex')}`
  } finally {
    seed.fill(0)
  }
}

function keypairPqc (existingPrivateKey) {
  if (existingPrivateKey !== undefined) {
    const normalizedPrivateKey = String(existingPrivateKey).toLowerCase()
    const publicKey = derivePqc(normalizedPrivateKey)
    return {
      publicKey,
      privateKey: normalizedPrivateKey
    }
  }

  const seed = crypto.randomBytes(PQC_SECRET_KEY_BYTES)
  try {
    const { publicKey: publicKeyBytes } = xwing.keygen(seed)
    return {
      publicKey: `${PQC_KEY_PREFIX}${Buffer.from(publicKeyBytes).toString('hex')}`,
      privateKey: `${PQC_KEY_PREFIX}${seed.toString('hex')}`
    }
  } finally {
    seed.fill(0)
  }
}

function encryptPqc (publicKey, plaintext, { prefix = true } = {}) {
  const pkBytes = extractPublicKey(publicKey)
  let sharedSecret
  let aesKey
  try {
    let encapsulated
    try {
      encapsulated = xwing.encapsulate(pkBytes)
    } catch {
      throw codedError('INVALID_PUBLIC_KEY', 'invalid post-quantum public key')
    }
    const kemCt = Buffer.from(encapsulated.cipherText)
    sharedSecret = Buffer.from(encapsulated.sharedSecret)
    const iv = crypto.randomBytes(IV_LEN)
    aesKey = Buffer.from(crypto.hkdfSync('sha256', sharedSecret, iv, AAD_DOMAIN, AES_KEY_LEN))
    const aad = Buffer.concat([AAD_DOMAIN, kemCt])

    const cipher = crypto.createCipheriv('aes-256-gcm', aesKey, iv)
    cipher.setAAD(aad)
    const ciphertext = Buffer.concat([
      cipher.update(Buffer.from(String(plaintext), 'utf8')),
      cipher.final()
    ])
    const authTag = cipher.getAuthTag()

    const payload = Buffer.concat([kemCt, iv, authTag, ciphertext]).toString('base64')
    return `${prefix ? ENCRYPTED_PREFIX : ''}${PQC_CIPHERTEXT_VERSION}${payload}`
  } finally {
    if (sharedSecret) sharedSecret.fill(0)
    if (aesKey) aesKey.fill(0)
  }
}

function decodePayload (encryptedValue, prefix) {
  let body = encryptedValue
  if (prefix) {
    if (!body.startsWith(ENCRYPTED_PREFIX)) return null
    body = body.slice(ENCRYPTED_PREFIX.length)
  }
  if (!body.startsWith(PQC_CIPHERTEXT_VERSION)) {
    throw codedError('MALFORMED_ENCRYPTED_DATA', 'could not decrypt because encrypted data appears malformed')
  }
  const b64 = body.slice(PQC_CIPHERTEXT_VERSION.length)
  if (b64.length < 4 || b64.length % 4 !== 0 || !STRICT_BASE64_REGEX.test(b64)) {
    throw codedError('MALFORMED_ENCRYPTED_DATA', 'could not decrypt because encrypted data appears malformed')
  }
  const raw = Buffer.from(b64, 'base64')
  if (raw.length < MIN_PAYLOAD_LEN || raw.toString('base64') !== b64) {
    throw codedError('MALFORMED_ENCRYPTED_DATA', 'could not decrypt because encrypted data appears malformed')
  }
  return raw
}

function decryptPqc (privateKey, encryptedValue, { prefix = true } = {}) {
  const value = String(encryptedValue)
  if (prefix && !value.startsWith(ENCRYPTED_PREFIX)) {
    return value
  }
  if (!privateKey || typeof privateKey !== 'string' || privateKey.length === 0) {
    throw codedError('MISSING_PRIVATE_KEY', 'could not decrypt because private key is missing')
  }

  const seed = extractSeed(privateKey)
  let sharedSecret
  let aesKey
  try {
    const raw = decodePayload(value, prefix)
    const kemCt = raw.subarray(0, PQC_KEM_CIPHERTEXT_BYTES)
    const iv = raw.subarray(PQC_KEM_CIPHERTEXT_BYTES, PQC_KEM_CIPHERTEXT_BYTES + IV_LEN)
    const authTag = raw.subarray(PQC_KEM_CIPHERTEXT_BYTES + IV_LEN, MIN_PAYLOAD_LEN)
    const ciphertext = raw.subarray(MIN_PAYLOAD_LEN)

    sharedSecret = Buffer.from(xwing.decapsulate(kemCt, seed))
    aesKey = Buffer.from(crypto.hkdfSync('sha256', sharedSecret, iv, AAD_DOMAIN, AES_KEY_LEN))
    const aad = Buffer.concat([AAD_DOMAIN, kemCt])

    const decipher = crypto.createDecipheriv('aes-256-gcm', aesKey, iv)
    decipher.setAAD(aad)
    decipher.setAuthTag(authTag)

    try {
      const plaintext = Buffer.concat([
        decipher.update(ciphertext),
        decipher.final()
      ])
      return plaintext.toString('utf8')
    } catch {
      throw codedError('WRONG_PRIVATE_KEY', 'could not decrypt using private key')
    }
  } finally {
    seed.fill(0)
    if (sharedSecret) sharedSecret.fill(0)
    if (aesKey) aesKey.fill(0)
  }
}

module.exports = {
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
}
