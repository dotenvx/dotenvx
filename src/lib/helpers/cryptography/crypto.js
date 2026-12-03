const {
  keypair: legacyKeypair,
  derive: legacyDerive,
  encrypt: legacyEncrypt,
  decrypt: legacyDecrypt
} = require('@dotenvx/primitives')

const {
  isPqcPublicKey,
  isPqcPrivateKey,
  isPqcCiphertext,
  keypairPqc,
  derivePqc,
  encryptPqc,
  decryptPqc
} = require('./pqc')

const LEGACY_PUBLIC_KEY_REGEX = /^(?:0[23][0-9a-f]{64}|04[0-9a-f]{128})$/i
const LEGACY_PRIVATE_KEY_REGEX = /^[0-9a-f]{64}$/i

function codedError (code, message) {
  const err = new Error(`[${code}] ${message}`)
  err.code = code
  return err
}

function isLegacyPublicKey (key) {
  return typeof key === 'string' && LEGACY_PUBLIC_KEY_REGEX.test(key)
}

function isLegacyPrivateKey (key) {
  return typeof key === 'string' && LEGACY_PRIVATE_KEY_REGEX.test(key)
}

function isValidPublicKey (key) {
  return isPqcPublicKey(key) || isLegacyPublicKey(key)
}

function keypair (existingPrivateKey, options = {}) {
  if (existingPrivateKey) {
    if (isPqcPrivateKey(existingPrivateKey)) {
      return keypairPqc(existingPrivateKey)
    }
    return legacyKeypair(existingPrivateKey)
  }

  if (options.legacy) {
    return legacyKeypair()
  }

  return keypairPqc()
}

function derive (privateKey) {
  if (isPqcPrivateKey(privateKey)) {
    return derivePqc(privateKey)
  }
  return legacyDerive(privateKey)
}

function encrypt (publicKey, value, options) {
  if (isPqcPublicKey(publicKey)) {
    return encryptPqc(publicKey, value, options)
  }
  return legacyEncrypt(publicKey, value, options)
}

function decrypt (privateKey, value, options = {}) {
  const prefix = options.prefix !== false
  if (prefix && (typeof value !== 'string' || !value.startsWith('encrypted:'))) {
    return value
  }

  if (isPqcCiphertext(value, { prefix })) {
    if (!privateKey || typeof privateKey !== 'string' || privateKey.length === 0) {
      throw codedError('MISSING_PRIVATE_KEY', 'could not decrypt because private key is missing')
    }
    if (isLegacyPrivateKey(privateKey)) {
      throw codedError('WRONG_PRIVATE_KEY', 'could not decrypt using private key')
    }
    if (!isPqcPrivateKey(privateKey)) {
      throw codedError('INVALID_PRIVATE_KEY', 'could not decrypt using private key')
    }
    return decryptPqc(privateKey, value, { prefix })
  }

  if (isPqcPrivateKey(privateKey)) {
    throw codedError('WRONG_PRIVATE_KEY', 'could not decrypt using private key')
  }

  return legacyDecrypt(privateKey, value, options)
}

module.exports = {
  isLegacyPublicKey,
  isLegacyPrivateKey,
  isValidPublicKey,
  isPqcPublicKey,
  isPqcPrivateKey,
  isPqcCiphertext,
  keypair,
  derive,
  encrypt,
  decrypt
}
