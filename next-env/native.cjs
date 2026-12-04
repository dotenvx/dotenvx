const platform = `${process.platform}-${process.arch}`

// Literal paths let Next.js trace the native files needed at runtime.
const bindings = {
  'darwin-arm64': () => require('./dotenvx-darwin-arm64.node'),
  'darwin-x64': () => require('./dotenvx-darwin-x64.node'),
  'linux-arm64': () => require('./dotenvx-linux-arm64.node'),
  'linux-x64': () => require('./dotenvx-linux-x64.node'),
  'win32-x64': () => require('./dotenvx-win32-x64.node')
}

if (!bindings[platform]) {
  throw new Error(`@dotenvx/next-env has no native addon for ${platform}`)
}

try {
  module.exports = bindings[platform]()
} catch (error) {
  const embedded = typeof dotenvxEmbeddedAddons === 'undefined' ? undefined : dotenvxEmbeddedAddons[platform]
  if (error.code !== 'MODULE_NOT_FOUND' || !embedded) throw error

  // Some serverless launchers ship this entry point without its native siblings.
  const fs = require('node:fs')
  const { tmpdir } = require('node:os')
  const { join } = require('node:path')
  const { gunzipSync } = require('node:zlib')
  const directory = fs.mkdtempSync(join(tmpdir(), 'dotenvx-next-env-'))
  const file = join(directory, 'dotenvx.node')
  const cleanup = () => {
    try {
      fs.rmSync(directory, { recursive: true, force: true })
    } catch {
      // Windows can keep the loaded DLL locked until the process exits.
    }
  }

  try {
    fs.writeFileSync(file, gunzipSync(Buffer.from(embedded, 'base64')), { mode: 0o600 })
    const binding = { exports: {} }
    process.dlopen(binding, file)
    module.exports = binding.exports
  } finally {
    cleanup()
  }
}
