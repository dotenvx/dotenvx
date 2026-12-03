const { encrypt } = require('./cryptography/crypto')

function encryptDeviceValue (value, publicKey) {
  return encrypt(publicKey, value, { prefix: false })
}

module.exports = encryptDeviceValue
