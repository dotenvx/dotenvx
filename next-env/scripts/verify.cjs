const fs = require('node:fs')
const path = require('node:path')
const os = require('node:os')
const { execFileSync } = require('node:child_process')
const release = require('./release.cjs')
const root = release.root
const pkg = release.manifest()
const output = path.join(root, 'artifacts')
const archive = path.join(output, release.filename(pkg.version))
const staged = fs.existsSync(path.join(root, 'release.json'))

if (!fs.existsSync(archive)) {
  if (staged) release.download()
  else {
    // Initial checks rebuild source using existing npm-native binaries. This
    // never creates a release manifest in the checkout or authorizes publication.
    const temporary = fs.mkdtempSync(path.join(os.tmpdir(), 'next-env-bootstrap-'))
    try {
      const info = JSON.parse(release.npm(['pack', `${release.name}@${pkg.version}`, '--ignore-scripts', '--json', '--pack-destination', temporary, `--registry=${release.registry}`]))[0]
      const old = release.inspect(path.join(temporary, info.filename), pkg.version, { policy: false })
      const binaries = path.join(temporary, 'built'); fs.mkdirSync(binaries)
      const embedded = Object.fromEntries(release.platforms.map(platform => [platform, require('node:zlib').gzipSync(old.binaries[platform]).toString('base64')]))
      fs.writeFileSync(path.join(binaries, 'index.cjs'), Buffer.concat([Buffer.from(`const dotenvxEmbeddedAddons = ${JSON.stringify(embedded)};\n`), Buffer.from(release.compiledBody(root))]))
      for (const platform of release.platforms) fs.writeFileSync(path.join(binaries, `dotenvx-${platform}.node`), old.binaries[platform])
      const snapshot = path.join(temporary, 'snapshot')
      fs.cpSync(root, snapshot, { recursive: true, filter: file => !/(^|[\\/])(node_modules|artifacts|dist|\.git)([\\/]|$)/.test(file) })
      release.stage({ source: root, tests: path.join(root, 'tests/load-env-config.test.cjs'), binaries, sourceCommit: '0'.repeat(40), directory: snapshot, output })
    } finally { fs.rmSync(temporary, { recursive: true, force: true, maxRetries: 10 }) }
  }
}
const inspected = release.inspect(archive, pkg.version)
if (staged) release.verify(archive)
else if (!Buffer.from(release.compiledBody()).equals(inspected.body)) throw new Error('Bootstrap bundle differs from current source')
// Restore only validated runtime files for local use and ordinary npm pack.
fs.mkdirSync(path.join(root, 'dist'), { recursive: true })
for (const file of release.packageFiles.filter(file => file.startsWith('dist/'))) fs.writeFileSync(path.join(root, file), inspected.contents[file], { mode: 0o644 })
if (!process.argv.includes('--runtime-only')) execFileSync(process.execPath, ['--test', path.join(root, 'tests/release.test.cjs')], { stdio: 'inherit' })
if (!process.argv.includes('--prepare')) {
  const temporary = fs.mkdtempSync(path.join(os.tmpdir(), 'next-env-install-'))
  try {
    release.npm(['install', '--offline', '--ignore-scripts', '--no-audit', '--no-fund', '--prefix', temporary, archive], { stdio: 'inherit' })
    const entry = path.join(temporary, 'node_modules/@dotenvx/next-env/dist/index.cjs')
    execFileSync(process.execPath, ['--test', path.join(root, 'tests/load-env-config.test.cjs')], { stdio: 'inherit', env: { ...process.env, NEXT_ENV_TEST_ENTRY: entry, DOTENVX_NO_TELEMETRY: 'true' } })
  } finally { fs.rmSync(temporary, { recursive: true, force: true, maxRetries: 10 }) }
}
