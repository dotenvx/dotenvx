const { currentPlatform } = require('./lib/platforms.cjs')
const { resolveNativeFile } = require('./lib/native-package.cjs')

// Literal imports let deployment tracers discover the platform addon files.
const bindings = {
  'darwin-arm64': () => require('@dotenvx/dotenvx-darwin-arm64/dotenvx.node'),
  'darwin-x64': () => require('@dotenvx/dotenvx-darwin-x86_64/dotenvx.node'),
  'linux-x64-gnu': () => require('@dotenvx/dotenvx-linux-x86_64/dotenvx.node'),
  'linux-arm64-gnu': () => require('@dotenvx/dotenvx-linux-arm64/dotenvx.node'),
  'linux-x64-musl': () => require('@dotenvx/dotenvx-linux-x86_64-musl/dotenvx.node'),
  'linux-arm64-musl': () => require('@dotenvx/dotenvx-linux-arm64-musl/dotenvx.node'),
  'win32-x64': () => require('@dotenvx/dotenvx-windows-x86_64/dotenvx.node'),
  'win32-arm64': () => require('@dotenvx/dotenvx-windows-arm64/dotenvx.node')
}
const platform = currentPlatform()
if (!bindings[platform]) throw new Error(`@dotenvx/dotenvx has no native package for ${platform}`)
try {
  module.exports = bindings[platform]()
} catch (cause) {
  if (cause.code !== 'MODULE_NOT_FOUND') throw cause
  // Local builds can use native/; published tarballs have no local fallback.
  module.exports = require(resolveNativeFile('dotenvx.node'))
}
