const fs = require('node:fs')
const path = require('node:path')
const { createRequire } = require('node:module')
const { platforms, currentPlatform } = require('./platforms.cjs')

function resolveNativeFile (file, { platform = currentPlatform(), root = path.resolve(__dirname, '..') } = {}) {
  const entry = platforms[platform]
  if (!entry) throw new Error(`@dotenvx/dotenvx has no native package for ${platform}`)
  const fromPackage = createRequire(path.join(root, 'package.json'))
  try {
    return fromPackage.resolve(`${entry.name}/${file}`)
  } catch (cause) {
    if (cause.code !== 'MODULE_NOT_FOUND') throw cause
    // Local native builds work before platform packages have been published.
    const local = path.join(root, 'native', file === 'dotenvx.node' ? `dotenvx-${platform}.node` : `dotenvx-cli-${platform}${file.endsWith('.exe') ? '.exe' : ''}`)
    if (fs.existsSync(local)) return local
    throw new Error(`Missing ${entry.name} for ${platform}. Reinstall @dotenvx/dotenvx with optional dependencies enabled (npm install --include=optional).`, { cause })
  }
}

module.exports = { resolveNativeFile }
