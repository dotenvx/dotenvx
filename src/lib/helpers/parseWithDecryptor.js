const { parse, parseSync, parsearrays, publickeys, keyringSync } = require('@dotenvx/primitives')
const { file } = require('@dotenvx/providers')
const { isPqcPublicKey } = require('./cryptography/crypto')
const { fileKeys, pqcKeyringSync } = require('./cryptography/pqcKeyring')
const {
  parse: parseWithPqc,
  parseSync: parseSyncWithPqc,
  parsearrays: parsearraysWithPqc
} = require('./cryptography/pqcParse')

const SERVER_SIDE_DECRYPTION_REQUIRED = 'SERVER_SIDE_DECRYPTION_REQUIRED'

function withFileKeys (src, options, sync = false) {
  const keys = file({ fk: options.fk })
  const pqcKeys = fileKeys({ fk: options.fk })
  const fallback = options.provider
  const custodies = {}
  const srcPublicKeys = publickeys(src)
  const hasPqcPubKey = srcPublicKeys.some(isPqcPublicKey)
  const environment = hasPqcPubKey
    ? pqcKeyringSync({ processEnv: options.processEnv || process.env, fk: [], provider: null })
    : keyringSync({ processEnv: options.processEnv || process.env, fk: [], provider: null })
  for (const key of srcPublicKeys) {
    if (environment[key]) custodies[key] = 'environment'
  }
  function found (publicKey, ring, source) {
    if (ring[publicKey]) custodies[publicKey] = source || 'custom'
    return ring
  }
  const provider = sync
    ? publicKey => {
      const ring = isPqcPublicKey(publicKey) ? pqcKeys.getSync(publicKey) : keys.getSync(publicKey)
      return ring[publicKey] ? found(publicKey, ring, '.env.keys') : found(publicKey, fallback ? fallback(publicKey) : {}, fallback && fallback.sourceFor && fallback.sourceFor(publicKey))
    }
    : async publicKey => {
      const ring = isPqcPublicKey(publicKey) ? await pqcKeys.get(publicKey) : await keys.get(publicKey)
      return ring[publicKey] ? found(publicKey, ring, '.env.keys') : found(publicKey, fallback ? await fallback(publicKey) : {}, fallback && fallback.sourceFor && fallback.sourceFor(publicKey))
    }
  return {
    ...options,
    custodies,
    provider,
    // Provider lookup requires a public key. Keep legacy key discovery for
    // encrypted files that do not declare one, and for error recovery.
    fk: srcPublicKeys.length ? [] : options.fk,
    fallbackFk: options.fk
  }
}

function decryptOptions (error) {
  const meta = error.meta || {}

  return {
    publicKey: meta.public_key,
    grantToken: meta.grant_token,
    error
  }
}

function parseOptionsWithoutProvider (options) {
  return {
    ...options,
    fk: options.fallbackFk,
    provider: null,
    decryptor: null
  }
}

function failedKeyAccessFallback (result, error) {
  return {
    ...result,
    errors: [error, ...(result.errors || [])]
  }
}

async function parseWithDecryptor (src, options = {}) {
  return parseWith(src, options, parse, parseWithPqc)
}

parseWithDecryptor.arrays = async function parsearraysWithDecryptor (src, options = {}) {
  return parseWith(src, options, parsearrays, parsearraysWithPqc)
}

async function parseWith (src, options, parser, pqcParser) {
  options = withFileKeys(src, options)
  try {
    return { ...await pqcParser(src, options, parser), custodies: options.custodies }
  } catch (error) {
    if (error.code !== SERVER_SIDE_DECRYPTION_REQUIRED || typeof options.decryptor !== 'function') {
      if (typeof options.provider !== 'function') throw error

      const result = await pqcParser(src, parseOptionsWithoutProvider(options), parser)
      return failedKeyAccessFallback(result, error)
    }

    try {
      const result = await options.decryptor(src, decryptOptions(error))
      return { ...await pqcParser(result.src, parseOptionsWithoutProvider(options), parser), custodies: { [decryptOptions(error).publicKey]: 'armor' } }
    } catch (decryptorError) {
      const result = await pqcParser(src, parseOptionsWithoutProvider(options), parser)
      return failedKeyAccessFallback(result, decryptorError)
    }
  }
}

parseWithDecryptor.sync = function parseWithDecryptorSync (src, options = {}) {
  options = withFileKeys(src, options, true)
  try {
    return { ...parseSyncWithPqc(src, options, parseSync), custodies: options.custodies }
  } catch (error) {
    if (error.code !== SERVER_SIDE_DECRYPTION_REQUIRED || typeof options.decryptor !== 'function') {
      if (typeof options.provider !== 'function') throw error

      const result = parseSyncWithPqc(src, parseOptionsWithoutProvider(options), parseSync)
      return failedKeyAccessFallback(result, error)
    }

    try {
      const result = options.decryptor(src, decryptOptions(error))
      return { ...parseSyncWithPqc(result.src, parseOptionsWithoutProvider(options), parseSync), custodies: { [decryptOptions(error).publicKey]: 'armor' } }
    } catch (decryptorError) {
      const result = parseSyncWithPqc(src, parseOptionsWithoutProvider(options), parseSync)
      return failedKeyAccessFallback(result, decryptorError)
    }
  }
}

module.exports = parseWithDecryptor
