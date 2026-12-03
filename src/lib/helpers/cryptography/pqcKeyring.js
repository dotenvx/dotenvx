const fs = require('fs')
const path = require('path')
const { scan, keyring: legacyKeyring, keyringSync: legacyKeyringSync } = require('@dotenvx/primitives')
const { derive, isPqcPublicKey, isPqcPrivateKey } = require('./crypto')

function normalizeFkPaths (fk, cwd = '.') {
  if (Array.isArray(fk)) {
    return fk.map(filepath => path.resolve(cwd, filepath))
  }
  if (fk === false) {
    return []
  }
  return [path.resolve(cwd, fk || '.env.keys')]
}

function matchingKey (source, publicKey) {
  const { scanned } = scan(source)
  for (const name of Object.keys(scanned)) {
    if (!name.startsWith('DOTENV_PRIVATE_KEY')) continue
    for (const value of scanned[name]) {
      for (const rawKey of value.split(',')) {
        const privateKey = rawKey.trim()
        if (!privateKey) continue
        try {
          if (derive(privateKey) === publicKey) {
            return { [publicKey]: privateKey }
          }
        } catch {
          // Invalid entries must not prevent finding another valid key.
        }
      }
    }
  }
  return {}
}

function fileKeys (options = {}) {
  const filepaths = normalizeFkPaths(options.fk, options.cwd)

  return {
    async get (publicKey) {
      for (const filepath of filepaths) {
        let source
        try {
          source = await fs.promises.readFile(filepath, 'utf8')
        } catch {
          continue
        }
        const ring = matchingKey(source, publicKey)
        if (ring[publicKey]) return ring
      }
      return {}
    },
    getSync (publicKey) {
      for (const filepath of filepaths) {
        let source
        try {
          source = fs.readFileSync(filepath, 'utf8')
        } catch {
          continue
        }
        const ring = matchingKey(source, publicKey)
        if (ring[publicKey]) return ring
      }
      return {}
    }
  }
}

function extractPrivateKeysFromSource (source) {
  const out = []
  const { scanned } = scan(source)
  for (const name of Object.keys(scanned)) {
    if (!name.startsWith('DOTENV_PRIVATE_KEY')) continue
    for (const value of scanned[name]) {
      for (const rawKey of value.split(',')) {
        const key = rawKey.trim()
        if (isPqcPrivateKey(key)) out.push(key)
      }
    }
  }
  return out
}

function collectEnvPqcKeys (processEnv = process.env) {
  const keys = []
  for (const [name, value] of Object.entries(processEnv || {})) {
    if (!name.startsWith('DOTENV_PRIVATE_KEY') || typeof value !== 'string') continue
    for (const rawKey of value.split(',')) {
      const key = rawKey.trim()
      if (isPqcPrivateKey(key)) keys.push(key)
    }
  }
  return keys
}

async function collectFilePqcKeys (fk, cwd = '.') {
  const keys = []
  for (const filepath of normalizeFkPaths(fk, cwd)) {
    try {
      const source = await fs.promises.readFile(filepath, 'utf8')
      keys.push(...extractPrivateKeysFromSource(source))
    } catch {
      // ignore missing/unreadable key files
    }
  }
  return keys
}

function collectFilePqcKeysSync (fk, cwd = '.') {
  const keys = []
  for (const filepath of normalizeFkPaths(fk, cwd)) {
    try {
      const source = fs.readFileSync(filepath, 'utf8')
      keys.push(...extractPrivateKeysFromSource(source))
    } catch {
      // ignore missing/unreadable key files
    }
  }
  return keys
}

function populatePqcEnvAndKeys (ring, processEnv, filePqcKeys) {
  for (const [name, value] of Object.entries(processEnv || {})) {
    if (name.startsWith('DOTENV_PUBLIC_KEY') && typeof value === 'string' && value) {
      ring[value] ||= ''
    }
  }

  for (const privKey of [...filePqcKeys, ...collectEnvPqcKeys(processEnv)]) {
    try {
      const pubKey = derive(privKey)
      ring[pubKey] = privKey
    } catch {
      // ignore invalid private keys
    }
  }
}

async function pqcKeyring (options = {}) {
  const processEnv = options.processEnv || process.env
  const ring = options.ring || {}
  const provider = options.provider

  const filePqcKeys = await collectFilePqcKeys(options.fk, options.cwd)
  populatePqcEnvAndKeys(ring, processEnv, filePqcKeys)

  const legacyRing = {}
  for (const [k, v] of Object.entries(ring)) {
    if (!isPqcPublicKey(k)) legacyRing[k] = v
  }
  await legacyKeyring({
    processEnv,
    fk: options.fk,
    ring: legacyRing,
    provider
  })
  Object.assign(ring, legacyRing)

  if (typeof provider === 'function') {
    for (const pubKey of Object.keys(ring)) {
      if (ring[pubKey] || !isPqcPublicKey(pubKey)) continue
      const resolved = await provider(pubKey)
      if (resolved && typeof resolved === 'object') {
        for (const [k, v] of Object.entries(resolved)) {
          if (v) ring[k] = v
        }
      }
    }
  }

  return ring
}

function pqcKeyringSync (options = {}) {
  const processEnv = options.processEnv || process.env
  const ring = options.ring || {}
  const provider = options.provider

  const filePqcKeys = collectFilePqcKeysSync(options.fk, options.cwd)
  populatePqcEnvAndKeys(ring, processEnv, filePqcKeys)

  const legacyRing = {}
  for (const [k, v] of Object.entries(ring)) {
    if (!isPqcPublicKey(k)) legacyRing[k] = v
  }
  legacyKeyringSync({
    processEnv,
    fk: options.fk,
    ring: legacyRing,
    provider
  })
  Object.assign(ring, legacyRing)

  if (typeof provider === 'function') {
    for (const pubKey of Object.keys(ring)) {
      if (ring[pubKey] || !isPqcPublicKey(pubKey)) continue
      const resolved = provider(pubKey)
      if (resolved && typeof resolved === 'object') {
        for (const [k, v] of Object.entries(resolved)) {
          if (v) ring[k] = v
        }
      }
    }
  }

  return ring
}

module.exports = {
  fileKeys,
  collectEnvPqcKeys,
  collectFilePqcKeys,
  collectFilePqcKeysSync,
  pqcKeyring,
  pqcKeyringSync
}
