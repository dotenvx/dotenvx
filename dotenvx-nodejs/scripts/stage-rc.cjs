const fs = require('node:fs')
const path = require('node:path')
const os = require('node:os')
const { execFileSync } = require('node:child_process')
const policy = require('./rc-release.cjs')

function stage ({ source, platformsDirectory, root = policy.sourceRoot, output, sourceCommit }) {
  const incoming = JSON.parse(fs.readFileSync(path.join(source, 'package.json'), 'utf8'))
  policy.validatePackage({ ...incoming, private: undefined })
  if (!/^[0-9a-f]{40}$/.test(sourceCommit || '')) throw new Error('Expected a full source commit')
  if (!output) throw new Error('Expected an output directory outside the package')
  const expectedPlatforms = Object.values(policy.platforms).map(entry => policy.filename(entry.name, incoming.version)).sort()
  if (JSON.stringify(fs.readdirSync(platformsDirectory).sort()) !== JSON.stringify(expectedPlatforms)) throw new Error('Expected exactly eight built platform archives')
  // Validate every incoming archive before changing the destination snapshot.
  for (const entry of Object.values(policy.platforms)) policy.inspectArchive(path.join(platformsDirectory, policy.filename(entry.name, incoming.version)), entry.name, incoming.version, { policy: false })
  const pkg = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8'))
  pkg.version = incoming.version
  pkg.optionalDependencies = incoming.optionalDependencies
  pkg.files = policy.sdkFiles
  pkg.publishConfig = policy.publishConfigFor(pkg.version)
  pkg.repository = policy.repoInfo
  pkg.homepage = `https://github.com/${policy.repository}/tree/main/dotenvx-nodejs#readme`
  delete pkg.private
  delete pkg.funding
  policy.validatePackage(pkg)
  for (const file of policy.sdkFiles.filter(file => !['README.md', 'CHANGELOG.md', 'LICENSE'].includes(file))) {
    const destination = path.join(root, file)
    fs.mkdirSync(path.dirname(destination), { recursive: true })
    fs.copyFileSync(path.join(source, file), destination)
  }
  // Root documentation remains authoritative; keep its Node copies identical.
  for (const file of ['README.md', 'CHANGELOG.md', 'LICENSE']) fs.copyFileSync(path.join(root, '..', file), path.join(root, file))
  fs.writeFileSync(path.join(root, 'package.json'), JSON.stringify(pkg, null, 2) + '\n')
  execFileSync(process.execPath, [path.join(root, 'scripts/version.cjs')], { stdio: 'inherit' })
  fs.mkdirSync(output, { recursive: true })
  if (fs.readdirSync(output).length) throw new Error('Stage into an empty artifact directory')
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'dotenvx-nodejs-stage-'))
  const packages = {}
  try {
    for (const name of policy.names) {
      const directory = path.join(work, 'package')
      fs.rmSync(directory, { recursive: true, force: true })
      fs.mkdirSync(directory)
      if (name === policy.core) {
        for (const file of policy.sdkFiles) {
          fs.mkdirSync(path.dirname(path.join(directory, file)), { recursive: true })
          fs.copyFileSync(path.join(root, file), path.join(directory, file))
        }
        const manifest = { ...pkg }
        delete manifest.scripts
        delete manifest.devDependencies
        fs.writeFileSync(path.join(directory, 'package.json'), JSON.stringify(manifest, null, 2) + '\n')
      } else {
        const archive = path.join(platformsDirectory, policy.filename(name, pkg.version))
        const inspected = policy.inspectArchive(archive, name, pkg.version, { policy: false })
        for (const file of inspected.files.filter(file => file !== 'package.json')) {
          fs.writeFileSync(path.join(directory, file), execFileSync('tar', ['-xOf', archive, `package/${file}`], { maxBuffer: 128 * 1024 * 1024 }), { mode: 0o755 })
        }
        const manifest = { ...inspected.pkg, publishConfig: policy.publishConfigFor(pkg.version), repository: policy.repoInfo }
        delete manifest.private
        fs.writeFileSync(path.join(directory, 'package.json'), JSON.stringify(manifest, null, 2) + '\n')
      }
      const packed = JSON.parse(execFileSync(process.platform === 'win32' ? 'npm.cmd' : 'npm', ['pack', '--ignore-scripts', '--json', '--pack-destination', output], { cwd: directory, encoding: 'utf8', shell: process.platform === 'win32' }))[0]
      if (packed.filename !== policy.filename(name, pkg.version)) throw new Error('Unexpected packed filename')
      const archive = path.join(output, packed.filename)
      policy.inspectArchive(archive, name, pkg.version, { root: name === policy.core ? root : undefined })
      packages[name] = { file: packed.filename, integrity: policy.integrity(archive) }
    }
    const data = { schema: 1, version: pkg.version, tag: `nodejs-v${pkg.version}`, source_commit: sourceCommit, packages }
    fs.writeFileSync(path.join(root, 'release.json'), JSON.stringify(data, null, 2) + '\n')
    policy.validateBundle(root, output, data.tag)
    return data
  } finally { fs.rmSync(work, { recursive: true, force: true }) }
}
if (require.main === module) {
  try {
    const [source, platformsDirectory, output, sourceCommit] = process.argv.slice(2)
    stage({ source, platformsDirectory, output, sourceCommit })
  } catch (error) { console.error(error.message); process.exitCode = 1 }
}
module.exports = { stage }
