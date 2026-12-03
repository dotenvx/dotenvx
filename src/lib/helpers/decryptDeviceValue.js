const { decrypt } = require('./cryptography/crypto')

function decryptDeviceValue (value, privateKey) {
  return decrypt(privateKey, value, { prefix: false })
}

module.exports = decryptDeviceValue
