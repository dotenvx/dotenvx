const fs = require('fs')
const path = require('path')
const { loadEnv } = require('./native.cjs')
const amber = require('./amber.cjs')
const { applyRedaction, refreshRedaction } = require('./redaction.cjs')

let initialEnv
let combinedEnv
let parsedEnv
let cachedLoadedEnvFiles = []
let previousLoadedEnvFiles = []

function updateInitialEnv (newEnv) {
  refreshRedaction()
  if (!initialEnv) {
    return
  }

  for (const [key, value] of Object.entries(newEnv)) {
    if (value === undefined) {
      delete initialEnv[key]
    } else {
      initialEnv[key] = value
    }
  }
}

function replaceProcessEnv (sourceEnv) {
  Object.keys(process.env).forEach((key) => {
    if (!key.startsWith('__NEXT_PRIVATE')) {
      if (sourceEnv[key] === undefined || sourceEnv[key] === '') {
        delete process.env[key]
      }
    }
  })

  Object.entries(sourceEnv).forEach(([key, value]) => {
    process.env[key] = value
  })
}

function processEnv (
  loadedEnvFiles,
  dir,
  log = console,
  forceReload = false,
  onReload,
  onResolved
) {
  refreshRedaction()
  if (!initialEnv) {
    initialEnv = Object.assign({}, process.env)
  }

  if (!forceReload && process.env.__NEXT_PROCESSED_ENV) {
    if (onResolved) onResolved(process.env)
    return [process.env]
  }

  const result = JSON.parse(loadEnv(JSON.stringify({
    cwd: path.resolve(dir || '.'),
    implicit_files: false,
    sources: loadedEnvFiles.map(({ path, contents }) => ({
      type: 'named',
      value: { path, contents }
    })),
    process_env: process.env,
    key_files: ['.env.keys']
  })))

  applyRedaction(result.secrets)
  for (const diagnostic of result.diagnostics) {
    const suffix = diagnostic.path ? ` (${diagnostic.path})` : ''
    log.error(`☠ ${diagnostic.message}${suffix}`)
  }
  if (result.fatal) {
    throw new Error(result.diagnostics.at(-1).message)
  }

  for (const [index, file] of result.files.entries()) {
    const envFile = loadedEnvFiles[index]
    if (onReload && !previousLoadedEnvFiles.some(
      item => item.contents === envFile.contents && item.path === envFile.path
    )) {
      onReload(envFile.path)
    }
    envFile.env = file.parsed
  }

  if (!loadedEnvFiles.length && !forceReload) {
    if (onResolved) onResolved(process.env)
    return [process.env]
  }

  const parsed = result.injected
  Object.assign(process.env, parsed)
  if (onResolved) onResolved(process.env)
  process.env.__NEXT_PROCESSED_ENV = 'true'

  if (!result.error_count && loadedEnvFiles.length && result.inject_summary && typeof log.warn === 'function') {
    log.warn(amber(result.inject_summary))
  }
  return [process.env, parsed]
}

function resetEnv () {
  if (initialEnv) {
    replaceProcessEnv(initialEnv)
  }
}

function loadEnvConfig (
  dir,
  dev,
  log = console,
  forceReload = false,
  onReload
) {
  refreshRedaction()
  if (!initialEnv) {
    initialEnv = Object.assign({}, process.env)
  }

  if (combinedEnv && !forceReload) {
    return {
      combinedEnv,
      parsedEnv,
      loadedEnvFiles: cachedLoadedEnvFiles
    }
  }

  combinedEnv = undefined
  parsedEnv = undefined
  replaceProcessEnv(initialEnv)

  previousLoadedEnvFiles = cachedLoadedEnvFiles
  cachedLoadedEnvFiles = []

  const isTest = process.env.NODE_ENV === 'test'
  const mode = isTest ? 'test' : dev ? 'development' : 'production'

  const dotenvFiles = [
    `.env.${mode}.local`,
    mode !== 'test' && '.env.local',
    `.env.${mode}`,
    '.env'
  ].filter(Boolean)

  for (const envFile of dotenvFiles) {
    const dotEnvPath = path.join(dir, envFile)

    try {
      const stats = fs.statSync(dotEnvPath)

      if (!stats.isFile() && !stats.isFIFO()) {
        continue
      }

      const contents = fs.readFileSync(dotEnvPath, 'utf8')

      cachedLoadedEnvFiles.push({
        path: envFile,
        contents,
        env: {}
      })
    } catch (err) {
      if (err.code !== 'ENOENT') {
        log.error(`Failed to load env from ${envFile}`, err)
      }
    }
  }

  const result = processEnv(
    cachedLoadedEnvFiles,
    dir,
    log,
    forceReload,
    onReload
  )

  combinedEnv = result[0]
  parsedEnv = result[1]

  return {
    combinedEnv,
    parsedEnv,
    loadedEnvFiles: cachedLoadedEnvFiles
  }
}

module.exports = {
  get initialEnv () {
    return initialEnv
  },
  updateInitialEnv,
  processEnv,
  resetEnv,
  loadEnvConfig
}
