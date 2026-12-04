const fs = require('node:fs')
const path = require('node:path')
const { execFileSync } = require('node:child_process')
const release = require('./rc-release.cjs')
const root = path.resolve(__dirname, '..')
const npm = (args, env) => execFileSync(process.platform === 'win32' ? 'npm.cmd' : 'npm', args, { cwd: root, env, stdio: 'inherit', shell: process.platform === 'win32' })

const staged = fs.existsSync(path.join(root, 'release.json'))
npm(['ci', '--ignore-scripts', staged ? '--omit=optional' : '--include=optional'])
let env = { ...process.env, DOTENVX_NO_TELEMETRY: 'true' }
if (staged) {
  if (!fs.existsSync(path.join(root, 'dist/rc'))) release.download(root, process.env.RELEASE_TAG)
  const archives = release.restore(root)
  env = { ...env, DOTENVX_TEST_CORE_ARCHIVE: archives.coreArchive, DOTENVX_TEST_PLATFORM_ARCHIVE: archives.platformArchive }
}
npm(['run', 'release:check'], env)
