const { keypair: _keypair } = require('../../../lib/helpers/cryptography/crypto')
const catchAndLog = require('../../../lib/helpers/catchAndLog')

async function keypair () {
  const { privateKey, legacy, classic } = this.opts()

  try {
    const json = _keypair(privateKey, { legacy: Boolean(legacy || classic) })
    console.log(JSON.stringify(json))
  } catch (error) {
    catchAndLog(error)
    return { exitCode: 1, error }
  }
}

module.exports = keypair
