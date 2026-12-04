const fs = require('node:fs')
const path = require('node:path')
const os = require('node:os')
const crypto = require('node:crypto')
const { execFileSync } = require('node:child_process')
const { gzipSync, gunzipSync } = require('node:zlib')
const root = path.resolve(__dirname, '..')
const name = '@dotenvx/next-env'
const repository = 'dotenvx/dotenvx'
const registry = 'https://registry.npmjs.org'
const platforms = ['darwin-arm64', 'darwin-x64', 'linux-arm64', 'linux-x64', 'win32-x64']
const sourceFiles = ['index.cjs', 'native.cjs', 'amber.cjs', 'redaction.cjs', 'redactOutput.cjs', 'README.md', 'CHANGELOG.md', 'LICENSE']
const packageFiles = ['dist/index.cjs', ...platforms.map(p => `dist/dotenvx-${p}.node`), 'README.md', 'CHANGELOG.md', 'LICENSE']
const publishConfig = { access: 'public', tag: 'latest', registry, provenance: true }
const repoInfo = { type: 'git', url: `git+https://github.com/${repository}.git`, directory: 'next-env' }
const equal = (a, b) => JSON.stringify(a) === JSON.stringify(b)
const json = file => JSON.parse(fs.readFileSync(file, 'utf8'))
const hash = file => 'sha512-' + crypto.createHash('sha512').update(fs.readFileSync(file)).digest('base64')
const filename = version => `dotenvx-next-env-${version}.tgz`
const text = bytes => bytes.toString().replaceAll('\r\n', '\n')
function npm (args, options = {}) { return execFileSync(process.platform === 'win32' ? 'npm.cmd' : 'npm', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], shell: process.platform === 'win32', ...options }) }
function stable (version) { if (typeof version !== 'string' || !/^(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)$/.test(version)) throw new Error('Expected an exact stable next-env version') }
function manifest (directory = root) {
  const pkg = json(path.join(directory, 'package.json'))
  stable(pkg.version)
  if (pkg.name !== name || pkg.private !== undefined || pkg.main !== 'dist/index.cjs' || Object.keys(pkg.dependencies || {}).length || Object.keys(pkg.optionalDependencies || {}).length) throw new Error('Only the standalone @dotenvx/next-env package may be published')
  return pkg
}
function snapshot (directory = root) {
  const files = [...sourceFiles, 'package.json', 'package-lock.json', 'tests/load-env-config.test.cjs', 'tests/fixtures/mlkem768.json']
  return Object.fromEntries(files.map(file => {
    if (fs.lstatSync(path.join(directory, file)).isSymbolicLink()) throw new Error('Source links are forbidden')
    return [file, crypto.createHash('sha256').update(text(fs.readFileSync(path.join(directory, file)))).digest('hex')]
  }))
}
function releaseManifest (directory = root, tag) {
  const pkg = manifest(directory)
  const data = json(path.join(directory, 'release.json'))
  if (data.schema !== 1 || data.version !== pkg.version || data.tag !== `next-env-v${pkg.version}` || tag && tag !== data.tag || !/^[0-9a-f]{40}$/.test(data.source_commit || '') || data.archive?.file !== filename(pkg.version) || !/^sha512-[A-Za-z0-9+/]{86}==$/.test(data.archive.integrity || '') || !equal(data.files, snapshot(directory))) throw new Error('Release source, tag, or artifact manifest mismatch')
  return data
}
function tar (archive, file) { return execFileSync('tar', file ? ['-xOf', archive, `package/${file}`] : ['-tzf', archive], { maxBuffer: 128 * 1024 * 1024 }) }
function bundle (bytes, binaries) {
  const prefix = 'const dotenvxEmbeddedAddons = '
  const newline = bytes.indexOf(10)
  const header = bytes.subarray(0, newline).toString()
  if (newline < 0 || !header.startsWith(prefix) || !header.endsWith(';')) throw new Error('Missing embedded native platform map')
  const map = JSON.parse(header.slice(prefix.length, -1))
  if (!equal(Object.keys(map).sort(), platforms.slice().sort())) throw new Error('Expected exactly five embedded platforms')
  for (const platform of platforms) {
    if (typeof map[platform] !== 'string' || !/^[A-Za-z0-9+/]+={0,2}$/.test(map[platform]) || !gunzipSync(Buffer.from(map[platform], 'base64'), { maxOutputLength: binaries[platform].length }).equals(binaries[platform])) throw new Error('Embedded addon differs from the native artifact')
  }
  return bytes.subarray(newline + 1)
}
function inspect (archive, version, { policy = true } = {}) {
  stable(version)
  const files = tar(archive).toString().split(/\r?\n/).filter(Boolean)
  const expected = ['package.json', ...packageFiles]
  if (files.some(file => !expected.map(p => `package/${p}`).includes(file) && !['package/', 'package/dist/'].includes(file)) || files.filter(file => !file.endsWith('/')).length !== expected.length) throw new Error('Unexpected archive files or paths')
  if (execFileSync('tar', ['-tvzf', archive], { encoding: 'utf8' }).split(/\r?\n/).filter(Boolean).some(line => !/^[-d]/.test(line))) throw new Error('Archive links and special entries are forbidden')
  const contents = Object.fromEntries(expected.map(file => [file, tar(archive, file)]))
  if (Object.values(contents).some(bytes => !bytes.length)) throw new Error('Missing or empty package file')
  const pkg = JSON.parse(contents['package.json'])
  if (pkg.name !== name || pkg.version !== version || pkg.main !== 'dist/index.cjs' || policy && pkg.scripts || pkg.private || Object.keys(pkg.dependencies || {}).length || Object.keys(pkg.optionalDependencies || {}).length) throw new Error('Unexpected package identity or lifecycle/dependencies')
  if (policy && (!equal(pkg.publishConfig, publishConfig) || !equal(pkg.repository, repoInfo) || !equal(pkg.files, packageFiles))) throw new Error('Archive must target only the public next-env package and npm latest with provenance')
  const binaries = Object.fromEntries(platforms.map(p => [p, contents[`dist/dotenvx-${p}.node`]]))
  return { contents, pkg, body: bundle(contents['dist/index.cjs'], binaries), binaries }
}
function compiledBody (directory = root) {
  return require(path.join(root, 'node_modules/esbuild')).buildSync({ absWorkingDir: directory, entryPoints: ['index.cjs'], bundle: true, external: ['./dotenvx-*.node'], platform: 'node', format: 'cjs', target: 'node16', legalComments: 'none', minify: true, write: false }).outputFiles[0].contents
}
function verify (archive, directory = root, tag) {
  const data = releaseManifest(directory, tag)
  if (hash(archive) !== data.archive.integrity) throw new Error('Release archive integrity mismatch')
  const inspected = inspect(archive, data.version)
  if (!Buffer.from(compiledBody(directory)).equals(inspected.body)) throw new Error('Bundled JavaScript differs from the checked-in source')
  for (const file of ['README.md', 'CHANGELOG.md', 'LICENSE']) if (text(inspected.contents[file]) !== text(fs.readFileSync(path.join(directory, file)))) throw new Error('Packaged documentation differs from source')
  return data
}
function pack (directory, destination) {
  fs.mkdirSync(destination, { recursive: true })
  const result = JSON.parse(npm(['pack', '--ignore-scripts', '--json', '--pack-destination', destination], { cwd: directory }))[0]
  return path.join(destination, result.filename)
}
function stage ({ source, tests, binaries, sourceCommit, directory = root, output, existing }) {
  const incoming = json(path.join(source, 'package.json'))
  stable(incoming.version)
  if (incoming.name !== name || !equal(incoming.repository, repoInfo) || !/^[0-9a-f]{40}$/.test(sourceCommit || '')) throw new Error('Unexpected source identity')
  if (!equal(fs.readdirSync(binaries).sort(), ['index.cjs', ...platforms.map(p => `dotenvx-${p}.node`)].sort())) throw new Error('Expected exactly the built bundle and five native addons')
  const native = Object.fromEntries(platforms.map(p => [p, fs.readFileSync(path.join(binaries, `dotenvx-${p}.node`))]))
  if (Object.values(native).some(bytes => !bytes.length)) throw new Error('Missing native addon')
  const built = fs.readFileSync(path.join(binaries, 'index.cjs'))
  bundle(built, native)
  if (!Buffer.from(compiledBody(source)).equals(bundle(built, native))) throw new Error('Built bundle differs from source')
  const pkg = { ...manifest(directory), version: incoming.version, files: packageFiles, publishConfig, repository: repoInfo }
  delete pkg.funding
  for (const file of sourceFiles) fs.copyFileSync(path.join(source, file), path.join(directory, file))
  const lock = json(path.join(source, 'package-lock.json'))
  const publicLock = json(path.join(directory, 'package-lock.json'))
  if (lock.packages['node_modules/esbuild']?.version !== publicLock.packages['node_modules/esbuild']?.version) throw new Error('Update the public compiler lock before syncing a compiler change')
  lock.version = pkg.version; lock.packages[''].version = pkg.version
  fs.writeFileSync(path.join(directory, 'package-lock.json'), JSON.stringify(lock, null, 2) + '\n')
  fs.writeFileSync(path.join(directory, 'package.json'), JSON.stringify(pkg, null, 2) + '\n')
  fs.mkdirSync(path.join(directory, 'tests/fixtures'), { recursive: true })
  fs.writeFileSync(path.join(directory, 'tests/load-env-config.test.cjs'), fs.readFileSync(tests, 'utf8').replaceAll("require.resolve('../../next-env')", "require.resolve(process.env.NEXT_ENV_TEST_ENTRY || '..')").replaceAll("require('../dotenvx-cli/fixtures/mlkem768.json')", "require('./fixtures/mlkem768.json')"))
  const localFixture = path.join(path.dirname(tests), 'fixtures/mlkem768.json')
  fs.copyFileSync(fs.existsSync(localFixture) ? localFixture : path.resolve(path.dirname(tests), '../dotenvx-cli/fixtures/mlkem768.json'), path.join(directory, 'tests/fixtures/mlkem768.json'))
  const temporary = fs.mkdtempSync(path.join(os.tmpdir(), 'next-env-stage-'))
  try {
    const staged = path.join(temporary, 'package'); fs.mkdirSync(path.join(staged, 'dist'), { recursive: true })
    for (const p of platforms) fs.writeFileSync(path.join(staged, `dist/dotenvx-${p}.node`), native[p], { mode: 0o644 })
    let entry = built
    let original
    if (existing) {
      original = inspect(existing, pkg.version)
      if (original.body.equals(bundle(built, native)) && platforms.every(p => original.binaries[p].equals(native[p]))) entry = original.contents['dist/index.cjs']
    }
    fs.writeFileSync(path.join(staged, 'dist/index.cjs'), entry)
    for (const file of ['README.md', 'CHANGELOG.md', 'LICENSE']) fs.copyFileSync(path.join(directory, file), path.join(staged, file))
    const releasePkg = { ...pkg }; delete releasePkg.scripts; delete releasePkg.devDependencies
    fs.writeFileSync(path.join(staged, 'package.json'), JSON.stringify(releasePkg, null, 2) + '\n')
    let archive = pack(staged, output)
    if (existing) {
      const candidate = inspect(archive, pkg.version)
      if (!Object.keys(candidate.contents).every(file => candidate.contents[file].equals(original.contents[file]))) throw new Error('Existing release archive has different contents')
      fs.copyFileSync(existing, archive)
    }
    const data = { schema: 1, version: pkg.version, tag: `next-env-v${pkg.version}`, source_commit: sourceCommit, files: snapshot(directory), archive: { file: path.basename(archive), integrity: hash(archive) } }
    fs.writeFileSync(path.join(directory, 'release.json'), JSON.stringify(data, null, 2) + '\n')
    verify(archive, directory)
    return data
  } finally { fs.rmSync(temporary, { recursive: true, force: true }) }
}
function download (directory = root) {
  const data = releaseManifest(directory, process.env.RELEASE_TAG || undefined)
  const output = path.join(directory, 'artifacts')
  fs.mkdirSync(output, { recursive: true })
  const temporary = fs.mkdtempSync(path.join(output, 'download-'))
  try {
    execFileSync('gh', ['release', 'download', data.tag, '--repo', repository, '--pattern', data.archive.file, '--dir', temporary], { stdio: 'inherit' })
    verify(path.join(temporary, data.archive.file), directory)
    fs.copyFileSync(path.join(temporary, data.archive.file), path.join(output, data.archive.file))
    return path.join(output, data.archive.file)
  } finally { fs.rmSync(temporary, { recursive: true, force: true }) }
}
function assertContext (env, pkg) {
  const ref = `refs/tags/next-env-v${pkg.version}`
  if (!(env.GITHUB_ACTIONS === 'true' && env.GITHUB_REPOSITORY === repository && env.GITHUB_REF === ref && env.RELEASE_TAG === ref.slice(10) && env.GITHUB_WORKFLOW_REF === `${repository}/.github/workflows/next-env.yml@${ref}` && (env.GITHUB_EVENT_NAME === 'push' || env.GITHUB_EVENT_NAME === 'workflow_dispatch' && env.PUBLISH === 'true'))) throw new Error('Publish only from the public next-env.yml workflow at its exact matching tag; manual retries require publish=true')
}
function view (spec, field) {
  try { return JSON.parse(npm(['view', spec, ...(field ? [field] : []), '--json', `--registry=${registry}`, '--prefer-online'])) } catch (error) { if (/E404/.test(String(error.stderr))) return null; throw error }
}
function protectTags (before, after, version, allowLatest = false) {
  const a = { ...before }, b = { ...after }
  if (allowLatest) { if (![a.latest, version].includes(b.latest)) throw new Error('Unexpected latest tag'); delete a.latest; delete b.latest }
  const sort = tags => JSON.stringify(Object.entries(tags).sort())
  if (sort(a) !== sort(b)) throw new Error('Unexpected npm dist-tag change')
}
async function publish ({ directory = root, env = process.env, read = view, runNpm = npm, wait = ms => new Promise(resolve => setTimeout(resolve, ms)), attempts = 40 } = {}) {
  const pkg = manifest(directory)
  assertContext(env, pkg)
  const archive = path.join(directory, 'artifacts', filename(pkg.version))
  verify(archive, directory, env.RELEASE_TAG)
  const before = read(name, 'dist-tags')
  if (!before?.latest) throw new Error('Cannot verify existing npm latest')
  stable(before.latest)
  const compare = (a, b) => {
    const x = a.split('.').map(BigInt), y = b.split('.').map(BigInt)
    for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] > y[i] ? 1 : -1
    return 0
  }
  if (compare(pkg.version, before.latest) < 0) throw new Error('Refusing to move latest backwards')
  const existing = read(`${name}@${pkg.version}`)
  if (!existing && before.latest === pkg.version) throw new Error("Registry latest refers to a missing version; inspect npm before retrying")
  if (existing) {
    if (existing.name !== name || existing.version !== pkg.version || existing.dist?.integrity !== hash(archive) || before.latest !== pkg.version) throw new Error('Existing immutable npm version differs or is not latest')
    return
  }
  protectTags(before, read(name, 'dist-tags'), pkg.version)
  verify(archive, directory, env.RELEASE_TAG)
  runNpm(['publish', archive, '--access', 'public', '--tag', 'latest', '--ignore-scripts', '--provenance', `--registry=${registry}`], { stdio: 'inherit' })
  for (let i = 0; i < attempts; i++) {
    const tags = read(name, 'dist-tags')
    protectTags(before, tags, pkg.version, true)
    const info = read(`${name}@${pkg.version}`)
    if (info && (info.name !== name || info.version !== pkg.version || info.dist?.integrity !== hash(archive))) throw new Error('Published package integrity differs')
    if (info && tags.latest === pkg.version) return
    await wait(3000)
  }
  throw new Error('Publication propagation was not verified; inspect npm before retrying')
}
if (require.main === module) Promise.resolve().then(() => {
  const [command, ...args] = process.argv.slice(2)
  if (command === 'stage') { const [source, tests, binaries, output, sourceCommit, existing] = args; return stage({ source, tests, binaries, output, sourceCommit, existing }) }
  if (command === 'download') return download()
  if (command === 'verify') return verify(path.join(root, 'artifacts', filename(manifest().version)), root, process.env.RELEASE_TAG || undefined)
  if (command === 'publish') return publish()
  throw new Error('Direct publishing is disabled; use the validated next-env workflow')
}).catch(error => { console.error(error.message); process.exitCode = 1 })
module.exports = { root, name, repository, registry, platforms, sourceFiles, packageFiles, publishConfig, repoInfo, manifest, snapshot, releaseManifest, tar, bundle, compiledBody, inspect, pack, stage, verify, download, assertContext, protectTags, publish, filename, hash, npm }
