const fs = require('node:fs')
const path = require('node:path')
const { resolveNativeFile } = require('./native-package.cjs')
const { currentPlatform } = require('./platforms.cjs')

// Only standalone executables qualify. npm shims (including older dotenvx
// JavaScript CLIs) must not call another shim and recurse through PATH.
const nativeHeaders = new Set([
  '7f454c46', // ELF
  'feedface', 'cefaedfe', 'feedfacf', 'cffaedfe', // Mach-O
  'cafebabe', 'bebafeca', 'cafebabf', 'bfbafeca' // Universal Mach-O
])

function isStandalone (file) {
  let fd
  try {
    fs.accessSync(file, fs.constants.X_OK)
    if (!fs.statSync(file).isFile()) return false
    fd = fs.openSync(file, 'r')
    const header = Buffer.alloc(4)
    if (fs.readSync(fd, header, 0, 4, 0) !== 4) return false
    return header.subarray(0, 2).toString('hex') === '4d5a' || nativeHeaders.has(header.toString('hex'))
  } catch {
    return false
  } finally {
    if (fd !== undefined) fs.closeSync(fd)
  }
}

function resolveCli ({ env = process.env, platform = process.platform, arch = process.arch, libc, root = path.resolve(__dirname, '..') } = {}) {
  if (env.DOTENVX_CLI) return path.resolve(env.DOTENVX_CLI)
  const searchPath = Object.entries(env).find(([key]) => platform === 'win32' ? key.toLowerCase() === 'path' : key === 'PATH')?.[1] || ''
  const executable = platform === 'win32' ? 'dotenvx.exe' : 'dotenvx'
  for (const directory of searchPath.split(platform === 'win32' ? ';' : ':')) {
    if (!directory) continue
    const candidate = path.resolve(directory, executable)
    if (isStandalone(candidate)) return candidate
  }

  return resolveNativeFile(executable, { platform: currentPlatform(platform, arch, libc), root })
}

module.exports = { resolveCli }
