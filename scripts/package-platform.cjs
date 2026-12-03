const fs = require('node:fs')
const path = require('node:path')
const { platforms, currentPlatform } = require('../lib/platforms.cjs')

function packagePlatform ({ platform = currentPlatform(), root = path.resolve(__dirname, '..'), output = path.join(root, 'dist/npm') } = {}) {
  const entry = platforms[platform]
  if (!entry) throw new Error(`Unsupported platform: ${platform}`)
  const pkg = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8'))
  const directory = path.join(output, entry.name.split('/')[1])
  const executable = entry.os === 'win32' ? 'dotenvx.exe' : 'dotenvx'
  // Start clean so a repeated build cannot package obsolete artifacts.
  fs.rmSync(directory, { recursive: true, force: true })
  fs.mkdirSync(directory, { recursive: true })
  fs.copyFileSync(path.join(root, 'native', `dotenvx-${platform}.node`), path.join(directory, 'dotenvx.node'))
  fs.copyFileSync(path.join(root, 'native', `dotenvx-cli-${platform}${entry.os === 'win32' ? '.exe' : ''}`), path.join(directory, executable))
  fs.chmodSync(path.join(directory, executable), 0o755)
  fs.copyFileSync(path.join(root, 'LICENSE'), path.join(directory, 'LICENSE'))
  const manifest = {
    name: entry.name,
    version: pkg.version,
    description: `dotenvx default CLI and Node.js addon for ${platform}`,
    license: pkg.license,
    repository: pkg.repository,
    os: [entry.os], cpu: [entry.cpu],
    ...(entry.libc ? { libc: [entry.libc] } : {}),
    main: 'dotenvx.node',
    files: ['dotenvx.node', executable, 'LICENSE'],
    engines: pkg.engines,
    publishConfig: { access: 'public', tag: 'next', provenance: false }
  }
  fs.writeFileSync(path.join(directory, 'package.json'), JSON.stringify(manifest, null, 2) + '\n')
  return directory
}

if (require.main === module) console.log(packagePlatform({ platform: process.argv[2] || currentPlatform() }))
module.exports = { packagePlatform }
