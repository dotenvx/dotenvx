const path = require('node:path')
const { fileURLToPath } = require('node:url')
const native = require('./native.cjs')
const { applyRedaction } = require('./lib/redaction.cjs')
const { validateOptions } = require('./lib/validateOptions.cjs')
const { resolveCli } = require('./lib/cli.cjs')

function environment (value) {
  const result = Object.create(null)
  for (const [key, item] of Object.entries(value)) {
    if (item !== undefined && item !== null) result[key] = String(item)
  }
  return result
}

function filePath (value) {
  if (value instanceof URL) return fileURLToPath(value)
  if (typeof value !== 'string') throw new TypeError('dotenvx paths must be strings or file URLs')
  return value
}

function optionsFor (options = {}, method = 'config') {
  validateOptions(options, method)
  const target = options.processEnv ?? process.env
  if (!target || typeof target !== 'object' || Array.isArray(target)) throw new TypeError('processEnv must be an object')
  const env = environment(target)
  if (options.noArmor === true) env.DOTENVX_NO_ARMOR = 'true'
  if (options.noKeyring === true || options.noNative === true) {
    env.DOTENVX_NO_KEYRING = 'true'
    env.DOTENVX_NO_NATIVE = 'true' // Compatibility with older standalone CLIs.
  }
  if (options.no1Password === true) env.DOTENVX_NO_1PASSWORD = 'true'
  if (options.noBitwarden === true) env.DOTENVX_NO_BITWARDEN = 'true'
  if (options.token !== undefined) env.DOTENVX_ARMOR_TOKEN = String(options.token)
  let sources = []
  let implicit = true
  const configuredPath = options.path ?? (!env.DOTENV_FILE && !env.DOTENV_PATH ? env.DOTENV_CONFIG_PATH : undefined)
  if (options.envs !== undefined) {
    if (!Array.isArray(options.envs)) throw new TypeError('envs must be an array')
    implicit = false
    sources = options.envs.map(source => {
      if (source.type === 'envFile') return { type: 'file', value: filePath(source.value) }
      if (source.type === 'env' && (typeof source.value === 'string' || Buffer.isBuffer(source.value))) return { type: 'inline', value: source.value.toString() }
      throw new TypeError('envs must contain envFile paths or env strings/Buffers')
    })
  } else if (configuredPath !== undefined) {
    implicit = false
    sources = (Array.isArray(configuredPath) ? configuredPath : [configuredPath]).map(value => ({ type: 'file', value: filePath(value) }))
  }
  const keyFiles = options.envKeysFile ?? options.keyFiles
  const input = {
    cwd: path.resolve(options.cwd || process.cwd()),
    process_env: env,
    sources,
    implicit_files: implicit,
    overload: options.overload ?? options.override ?? env.DOTENV_CONFIG_OVERRIDE === 'true',
    strict: options.strict ?? false,
    ignore: typeof options.ignore === 'string' ? options.ignore.split(',') : options.ignore || [],
    convention: options.convention,
    environment_name: options.environment,
    resolve_references: options.resolveReferences ?? false,
    no_1password: options.no1Password === true,
    no_bitwarden: options.noBitwarden === true
  }
  if (options.exec !== undefined) input.exec = options.exec
  if (options.expand !== undefined) input.expand = options.expand
  if (keyFiles !== undefined) input.key_files = (Array.isArray(keyFiles) ? keyFiles : [keyFiles]).map(filePath)
  if (method !== 'parse') input.custody_cli = resolveCli({ env })
  return { input, options, target, env }
}

function diagnosticError (diagnostic) {
  const error = new Error(diagnostic.message)
  error.code = diagnostic.code
  if (diagnostic.path) error.path = diagnostic.path
  return error
}

function report (loaded, prepared, summary = false) {
  applyRedaction(loaded.secrets || [])
  const { options, env } = prepared
  const silent = options.logLevel === 'silent'
  const quiet = options.quiet === true || (env.DOTENV_QUIET ?? env.DOTENV_CONFIG_QUIET) === 'true'
  const warning = diagnostic => diagnostic.code === 'EXEC_DISABLED' && !diagnostic.strict
  for (const diagnostic of loaded.diagnostics) {
    if (!silent) process.stderr.write(`${warning(diagnostic) ? '⚠' : '☠'} ${diagnostic.message}\n`)
  }
  const errors = loaded.diagnostics.filter(diagnostic => !warning(diagnostic))
  const error = errors.length ? diagnosticError(errors.at(-1)) : undefined
  if (loaded.fatal) throw error || new Error('dotenvx loading failed')
  if (summary && !quiet && !silent && !['error', 'warn'].includes(options.logLevel) && !loaded.error_count && loaded.files.length) {
    process.stderr.write(`${loaded.inject_summary}\n`)
  }
  return error
}

function config (options = {}) {
  const prepared = optionsFor(options, 'config')
  const loaded = JSON.parse(native.loadEnvSync(JSON.stringify(prepared.input)))
  const error = report(loaded, prepared, true)
  for (const [key, value] of Object.entries(loaded.injected)) {
    Object.defineProperty(prepared.target, key, { value, configurable: true, enumerable: true, writable: true })
  }
  return error ? { parsed: loaded.values, error } : { parsed: loaded.values }
}

function parse (source, options = {}) {
  if (typeof source !== 'string' && !Buffer.isBuffer(source)) throw new TypeError('source must be a string or Buffer')
  const prepared = optionsFor(options, 'parse')
  const result = JSON.parse(native.parseEnv(source.toString(), JSON.stringify({
    process_env: prepared.input.process_env,
    private_key: options.privateKey,
    overload: prepared.input.overload,
    exec: options.exec,
    expand: options.expand
  })))
  const ignored = new Set(prepared.input.ignore)
  result.diagnostics = result.diagnostics.filter(error => !ignored.has(error.code))
  result.diagnostics = result.diagnostics.map(error => ({ ...error, strict: options.strict === true }))
  report({ ...result, fatal: options.strict === true && result.diagnostics.length > 0 }, prepared)
  return result.parsed
}

function getResult (key, loaded, prepared) {
  report(loaded, prepared)
  const values = prepared.options.all ? loaded.environment : loaded.values
  if (key !== undefined) return Object.hasOwn(values, key) ? values[key] : undefined
  const format = prepared.options.format
  if (!format) return values
  if (!['eval', 'eval-export', 'shell', 'colon'].includes(format)) throw new TypeError(`Unknown dotenvx output format: ${format}`)
  const quote = value => `'${value.replaceAll("'", "'\\''")}'`
  return Object.keys(values).sort().map(name => {
    if (format === 'eval' || format === 'eval-export') {
      if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(name)) throw new TypeError(`Cannot export invalid shell variable name: ${name}`)
      return `${format === 'eval-export' ? 'export ' : ''}${name}=${quote(values[name])}`
    }
    if (format === 'shell') return `${name}=${values[name]}`
    if (format === 'colon') return `${name}:${values[name]}`
    throw new TypeError(`Unknown dotenvx output format: ${format}`)
  }).join(format === 'eval' || format === 'eval-export' ? '\n' : ' ')
}

function get (key, options = {}) {
  if (key !== undefined && typeof key !== 'string') throw new TypeError('key must be a string')
  const prepared = optionsFor(options, 'get')
  return getResult(key, JSON.parse(native.loadEnvSync(JSON.stringify(prepared.input))), prepared)
}

const getSync = get

module.exports = { config, parse, get, getSync }
