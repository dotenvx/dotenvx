const common = ['processEnv', 'overload', 'override', 'strict', 'ignore', 'logLevel', 'exec', 'expand']
const loading = [...common, 'path', 'envs', 'cwd', 'envKeysFile', 'keyFiles', 'convention', 'environment', 'encoding', 'quiet', 'resolveReferences', 'token']
const allowed = {
  config: new Set(loading),
  parse: new Set([...common, 'privateKey']),
  get: new Set([...loading, 'all', 'format'])
}
const sourceOptions = new Set(['type', 'value'])
// 2.x options that turned off a place to look for private keys.
const removed = new Set(['noArmor', 'noNative', 'noKeyring', 'no1Password', 'noBitwarden', 'noOps'])
const booleans = ['overload', 'override', 'strict', 'exec', 'expand', 'quiet', 'all', 'resolveReferences']

function record (value, keys, context) {
  if (!value || typeof value !== 'object' || ![Object.prototype, null].includes(Object.getPrototypeOf(value))) {
    throw new TypeError(`dotenvx ${context} must be an options object`)
  }
  for (const name of Reflect.ownKeys(value)) {
    if (!keys.has(name) && removed.has(name)) throw new TypeError(`${name} was removed in dotenvx 3.0. Just delete it.`)
    if (!keys.has(name)) throw new TypeError(`Unsupported dotenvx ${context} option: ${String(name)}`)
  }
}

function validateOptions (options, method) {
  record(options, allowed[method], method)
  for (const name of booleans) {
    if (options[name] !== undefined && typeof options[name] !== 'boolean') {
      throw new TypeError(`dotenvx ${method} option ${name} must be a boolean`)
    }
  }
  for (const name of ['privateKey', 'token', 'cwd', 'environment']) {
    if (options[name] !== undefined && typeof options[name] !== 'string') {
      throw new TypeError(`dotenvx ${method} option ${name} must be a string`)
    }
  }
  if (options.processEnv !== undefined && (!options.processEnv || typeof options.processEnv !== 'object' || Array.isArray(options.processEnv))) {
    throw new TypeError('processEnv must be an object')
  }
  if (options.ignore !== undefined && typeof options.ignore !== 'string' &&
      !(Array.isArray(options.ignore) && options.ignore.every(code => typeof code === 'string'))) {
    throw new TypeError(`dotenvx ${method} option ignore must be a string or an array of strings`)
  }
  for (const [name, values] of Object.entries({
    logLevel: ['error', 'warn', 'info', 'silent'],
    format: ['eval', 'eval-export', 'shell', 'colon'],
    convention: ['nextjs', 'flow', 'rails']
  })) {
    if (options[name] !== undefined && !values.includes(options[name])) {
      throw new TypeError(`dotenvx ${method} option ${name} must be one of: ${values.join(', ')}`)
    }
  }
  if (options.encoding !== undefined && !['utf8', 'utf-8'].includes(options.encoding)) {
    throw new TypeError('This beta supports UTF-8 env files (encoding: utf8 or utf-8)')
  }
  if (options.envs !== undefined) {
    if (!Array.isArray(options.envs)) throw new TypeError('envs must be an array')
    for (const [index, source] of options.envs.entries()) record(source, sourceOptions, `${method} envs[${index}]`)
  }
}

module.exports = { validateOptions }
