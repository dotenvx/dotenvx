const {
  parse: primitivesParse,
  parseSync: primitivesParseSync,
  parsearrays: primitivesParsearrays,
  parsearraysSync: primitivesParsearraysSync,
  scan,
  upsert,
  publickeys
} = require('@dotenvx/primitives')

const { PQC_FULL_PREFIX, isPqcPublicKey, isPqcPrivateKey, isPqcCiphertext, decryptPqc } = require('./pqc')
const {
  pqcKeyring,
  pqcKeyringSync,
  collectFilePqcKeys,
  collectFilePqcKeysSync
} = require('./pqcKeyring')

function toSourceString (src) {
  return Buffer.isBuffer(src) ? src.toString('utf8') : String(src)
}

function findPqcEncryptedEntries (srcStr, options) {
  const { scanned } = scan(srcStr, { ik: options.ik, ek: options.ek })
  const entries = []
  for (const [key, values] of Object.entries(scanned)) {
    if (values.some(value => isPqcCiphertext(value))) {
      entries.push([key, values])
    }
  }
  return entries
}

function buildOrderedCandidates (srcStr, ring, extraFileKeys) {
  const seen = new Set()
  const ordered = []

  function add (key) {
    if (isPqcPrivateKey(key) && !seen.has(key)) {
      seen.add(key)
      ordered.push(key)
    }
  }

  for (const pubKey of publickeys(srcStr)) {
    if (isPqcPublicKey(pubKey) && ring[pubKey]) {
      add(ring[pubKey])
    }
  }
  for (const privKey of Object.values(ring)) {
    add(privKey)
  }
  for (const privKey of extraFileKeys) {
    add(privKey)
  }

  return ordered
}

function tryDecryptValue (value, candidates) {
  for (const privKey of candidates) {
    try {
      return { ok: true, value: decryptPqc(privKey, value) }
    } catch {
      // Try next candidate private key.
    }
  }
  return { ok: false, value }
}

function decryptPqcSource (srcStr, entries, candidates) {
  let nextSrc = srcStr
  for (const [key, values] of entries) {
    const decryptedValues = []
    let allDecrypted = true
    for (const val of values) {
      if (isPqcCiphertext(val)) {
        const attempt = tryDecryptValue(val, candidates)
        if (!attempt.ok) {
          allDecrypted = false
          break
        }
        decryptedValues.push(attempt.value)
      } else {
        decryptedValues.push(val)
      }
    }
    if (allDecrypted) {
      nextSrc = upsert(nextSrc, key, decryptedValues)
    }
  }
  return nextSrc
}

function stripPqcFromProcessEnv (processEnv) {
  const cloned = { ...processEnv }
  for (const [key, value] of Object.entries(cloned)) {
    if (!key.startsWith('DOTENV_PRIVATE_KEY') || typeof value !== 'string') continue
    const filtered = value
      .split(',')
      .map(part => part.trim())
      .filter(part => part && !isPqcPrivateKey(part))
      .join(',')
    cloned[key] = filtered
  }
  return cloned
}

function hasRemainingLegacyCiphertext (srcStr, options) {
  const { scanned } = scan(srcStr, { ik: options.ik, ek: options.ek })
  for (const values of Object.values(scanned)) {
    if (values.some(val => typeof val === 'string' && val.startsWith('encrypted:') && !isPqcCiphertext(val))) {
      return true
    }
  }
  return false
}

function makeForwardOptions (options, pqcRing, decryptedSrc) {
  const nextOptions = {
    ...options,
    processEnv: stripPqcFromProcessEnv(options.processEnv || process.env)
  }

  if (
    Array.isArray(options.fk) &&
    options.fk.length === 0 &&
    options.fallbackFk &&
    hasRemainingLegacyCiphertext(decryptedSrc, options)
  ) {
    nextOptions.fk = options.fallbackFk
  }

  if (typeof options.provider === 'function') {
    const origProvider = options.provider
    nextOptions.provider = publicKey => {
      if (isPqcPublicKey(publicKey)) {
        return pqcRing[publicKey] ? { [publicKey]: pqcRing[publicKey] } : {}
      }
      return origProvider(publicKey)
    }
  }

  return nextOptions
}

function seedPqcRing (srcStr) {
  const ring = {}
  for (const pubKey of publickeys(srcStr)) {
    if (isPqcPublicKey(pubKey)) {
      ring[pubKey] = ''
    }
  }
  return ring
}

async function resolvePqcAsync (srcStr, options) {
  const entries = findPqcEncryptedEntries(srcStr, options)
  if (entries.length === 0) return { src: srcStr, options }

  const ring = seedPqcRing(srcStr)
  await pqcKeyring({
    processEnv: options.processEnv || process.env,
    fk: options.fk,
    cwd: options.cwd,
    ring,
    provider: options.provider
  })

  const extraFk = options.fallbackFk && Array.isArray(options.fk) && options.fk.length === 0
    ? await collectFilePqcKeys(options.fallbackFk, options.cwd)
    : []
  const candidates = buildOrderedCandidates(srcStr, ring, extraFk)
  const decryptedSrc = decryptPqcSource(srcStr, entries, candidates)
  return { src: decryptedSrc, options: makeForwardOptions(options, ring, decryptedSrc) }
}

function resolvePqcSync (srcStr, options) {
  const entries = findPqcEncryptedEntries(srcStr, options)
  if (entries.length === 0) return { src: srcStr, options }

  const ring = seedPqcRing(srcStr)
  pqcKeyringSync({
    processEnv: options.processEnv || process.env,
    fk: options.fk,
    cwd: options.cwd,
    ring,
    provider: options.provider
  })

  const extraFk = options.fallbackFk && Array.isArray(options.fk) && options.fk.length === 0
    ? collectFilePqcKeysSync(options.fallbackFk, options.cwd)
    : []
  const candidates = buildOrderedCandidates(srcStr, ring, extraFk)
  const decryptedSrc = decryptPqcSource(srcStr, entries, candidates)
  return { src: decryptedSrc, options: makeForwardOptions(options, ring, decryptedSrc) }
}

async function parse (src, options = {}, parseImpl = primitivesParse) {
  const srcStr = toSourceString(src)
  if (!srcStr.includes(PQC_FULL_PREFIX)) {
    return parseImpl(src, options)
  }
  const resolved = await resolvePqcAsync(srcStr, options)
  return parseImpl(resolved.src, resolved.options)
}

function parseSync (src, options = {}, parseSyncImpl = primitivesParseSync) {
  const srcStr = toSourceString(src)
  if (!srcStr.includes(PQC_FULL_PREFIX)) {
    return parseSyncImpl(src, options)
  }
  const resolved = resolvePqcSync(srcStr, options)
  return parseSyncImpl(resolved.src, resolved.options)
}

async function parsearrays (src, options = {}, parsearraysImpl = primitivesParsearrays) {
  const srcStr = toSourceString(src)
  if (!srcStr.includes(PQC_FULL_PREFIX)) {
    return parsearraysImpl(src, options)
  }
  const resolved = await resolvePqcAsync(srcStr, options)
  return parsearraysImpl(resolved.src, resolved.options)
}

function parsearraysSync (src, options = {}, parsearraysSyncImpl = primitivesParsearraysSync) {
  const srcStr = toSourceString(src)
  if (!srcStr.includes(PQC_FULL_PREFIX)) {
    return parsearraysSyncImpl(src, options)
  }
  const resolved = resolvePqcSync(srcStr, options)
  return parsearraysSyncImpl(resolved.src, resolved.options)
}

module.exports = {
  parse,
  parseSync,
  parsearrays,
  parsearraysSync
}
