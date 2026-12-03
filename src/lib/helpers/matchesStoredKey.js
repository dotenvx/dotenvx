const { derive } = require('./cryptography/crypto')

module.exports = function matchesStoredKey (publicKey, value) {
  try { return derive(value) === publicKey } catch { return false }
}
