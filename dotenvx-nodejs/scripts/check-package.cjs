const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { execFileSync } = require('node:child_process')
const { platforms } = require('../lib/platforms.cjs')
const pkg = require('../package.json')

// Test locally staged platform archives without publishing them.
function validateArtifact (archive, entry) {
  const manifest = JSON.parse(execFileSync('tar', ['-xOf', archive, 'package/package.json'], { encoding: 'utf8' }))
  for (const [key, value] of Object.entries({ name: entry.name, version: pkg.version, os: [entry.os], cpu: [entry.cpu], ...(entry.libc ? { libc: [entry.libc] } : {}) })) {
    assert.deepEqual(manifest[key], value, `unexpected ${key}`)
  }
  for (const file of ['dotenvx.node', entry.os === 'win32' ? 'dotenvx.exe' : 'dotenvx']) {
    assert.ok(execFileSync('tar', ['-xOf', archive, `package/${file}`], { maxBuffer: 128 * 1024 * 1024 }).length, `empty ${file}`)
  }
  assert.equal(manifest.scripts, undefined)
}

function checkPackage () {
  assert.deepEqual(pkg.dependencies || {}, {})
  assert.equal(pkg.publishConfig.tag, pkg.version.includes('-rc') ? 'next' : 'latest')
  assert.deepEqual(Object.keys(pkg.optionalDependencies).sort(), Object.values(platforms).map(p => p.name).sort())
  for (const entry of Object.values(platforms)) assert.equal(pkg.optionalDependencies[entry.name], pkg.version)
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'dotenvx-pack-check-'))
  try {
    const npm = process.platform === 'win32' ? 'npm.cmd' : 'npm'
    const result = JSON.parse(execFileSync(npm, ['pack', '--ignore-scripts', '--json', '--pack-destination', directory], { cwd: path.resolve(__dirname, '..'), encoding: 'utf8', shell: process.platform === 'win32' }))[0]
    const files = result.files.map(file => file.path)
    for (const file of ['index.cjs', 'index.mjs', 'index.d.ts', 'config.cjs', 'config.mjs', 'config.d.ts', 'native.cjs', 'bin/dotenvx.cjs', 'lib/native-package.cjs', 'LICENSE', 'README.md', 'CHANGELOG.md']) assert.ok(files.includes(file), `missing ${file}`)
    assert.ok(!files.some(file => /(^|\/)(src|tests|native|target|node_modules|scripts)\//.test(file) || /\.(node|exe)$/.test(file) || /(^|\/)\.env/.test(file)), 'Unexpected development or native files in the core package')
    console.log(`${result.filename}: ${result.size} bytes packed, ${result.unpackedSize} bytes unpacked; ${files.length} files`)
  } finally {
    fs.rmSync(directory, { recursive: true, force: true })
  }
}
if (require.main === module) checkPackage()
module.exports = { validateArtifact, checkPackage }
