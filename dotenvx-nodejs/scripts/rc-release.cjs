const fs = require('node:fs')
const path = require('node:path')
const crypto = require('node:crypto')
const os = require('node:os')
const { execFileSync } = require('node:child_process')

const repository = 'dotenvx/dotenvx'
const registry = 'https://registry.npmjs.org'
const core = '@dotenvx/dotenvx'
const sourceRoot = path.resolve(__dirname, '..')
// The publication allowlist is independent of the SDK's runtime platform table.
const platforms = {
  'darwin-arm64': { name: '@dotenvx/dotenvx-darwin-arm64', os: 'darwin', cpu: 'arm64', runner: 'macos-15' },
  'darwin-x64': { name: '@dotenvx/dotenvx-darwin-x86_64', os: 'darwin', cpu: 'x64', runner: 'macos-15-intel' },
  'linux-x64-gnu': { name: '@dotenvx/dotenvx-linux-x86_64', os: 'linux', cpu: 'x64', libc: 'glibc', runner: 'ubuntu-24.04' },
  'linux-arm64-gnu': { name: '@dotenvx/dotenvx-linux-arm64', os: 'linux', cpu: 'arm64', libc: 'glibc', runner: 'ubuntu-24.04-arm' },
  'linux-x64-musl': { name: '@dotenvx/dotenvx-linux-x86_64-musl', os: 'linux', cpu: 'x64', libc: 'musl', runner: 'ubuntu-24.04', container: true },
  'linux-arm64-musl': { name: '@dotenvx/dotenvx-linux-arm64-musl', os: 'linux', cpu: 'arm64', libc: 'musl', runner: 'ubuntu-24.04-arm', container: true },
  'win32-x64': { name: '@dotenvx/dotenvx-windows-x86_64', os: 'win32', cpu: 'x64', runner: 'windows-2022' },
  'win32-arm64': { name: '@dotenvx/dotenvx-windows-arm64', os: 'win32', cpu: 'arm64', runner: 'windows-11-arm' }
}
const names = [...Object.values(platforms).map(entry => entry.name), core]
const sdkFiles = ['index.cjs', 'index.mjs', 'index.d.ts', 'config.cjs', 'config.mjs', 'config.d.ts', 'native.cjs', 'bin/dotenvx.cjs', 'lib/cli.cjs', 'lib/native-package.cjs', 'lib/platforms.cjs', 'lib/redaction.cjs', 'lib/redactOutput.cjs', 'lib/validateOptions.cjs', 'skills/dotenvx/SKILL.md', 'README.md', 'CHANGELOG.md', 'LICENSE']
// A release candidate goes out under next. A stable release goes out under latest.
const channel = version => version.includes('-rc') ? 'next' : 'latest'
const publishConfigFor = version => ({ access: 'public', tag: channel(version), registry, provenance: true })
const repoInfo = { type: 'git', url: `git+https://github.com/${repository}.git`, directory: 'dotenvx-nodejs' }
const equal = (a, b) => JSON.stringify(a) === JSON.stringify(b)

const number = '(0|[1-9][0-9]*)'
const releaseVersion = new RegExp(`^3\\.${number}\\.${number}(?:-rc${number})?$`)
function assertVersion (version) {
  if (typeof version !== 'string' || !releaseVersion.test(version)) throw new Error('This release path accepts only 3.x.y and 3.x.y-rcN')
}
// Orders what npm already has against this release. An RC sorts before its stable version.
function newer (left, right) {
  const parts = version => {
    const match = version.match(/^(\d+)\.(\d+)\.(\d+)(?:-rc(\d+))?$/)
    if (!match) throw new Error(`Cannot compare npm version: ${version}`)
    return match.slice(1).map(part => part === undefined ? Infinity : Number(part))
  }
  const [a, b] = [parts(left), parts(right)]
  const index = a.findIndex((part, i) => part !== b[i])
  return index !== -1 && a[index] > b[index]
}
function validatePackage (pkg) {
  assertVersion(pkg.version)
  if (pkg.name !== core || pkg.private !== undefined) throw new Error('Expected the public @dotenvx/dotenvx package without a private flag')
  const expected = Object.fromEntries(Object.values(platforms).map(entry => [entry.name, pkg.version]))
  if (!equal(Object.keys(pkg.optionalDependencies || {}).sort(), Object.keys(expected).sort()) || Object.entries(expected).some(([name, version]) => pkg.optionalDependencies[name] !== version)) throw new Error('All eight optional dependencies must use the exact release version')
  if (Object.keys(pkg.dependencies || {}).length) throw new Error('Unexpected core runtime dependencies')
}
function filename (name, version) { return `${name.slice(1).replace('/', '-')}-${version}.tgz` }
function integrity (archive) { return 'sha512-' + crypto.createHash('sha512').update(fs.readFileSync(archive)).digest('base64') }
function readJson (file) { return JSON.parse(fs.readFileSync(file, 'utf8')) }
function npm (args, options = {}) {
  return execFileSync(process.platform === 'win32' ? 'npm.cmd' : 'npm', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], shell: process.platform === 'win32', ...options })
}
function view (spec, field) {
  try { return JSON.parse(npm(['view', spec, ...(field ? [field] : []), '--json', `--registry=${registry}`, '--prefer-online', '--fetch-retries=0', '--fetch-timeout=15000'])) } catch (error) {
    if (/E404/.test(String(error.stderr))) return null
    throw error
  }
}
function tar (archive, file) {
  return execFileSync('tar', file ? ['-xOf', archive, `package/${file}`] : ['-tzf', archive], { maxBuffer: 128 * 1024 * 1024 })
}
function inspectArchive (archive, name, version, { policy = true, root } = {}) {
  assertVersion(version)
  if (!names.includes(name)) throw new Error('Package is outside the publication allowlist')
  const pkg = JSON.parse(tar(archive, 'package.json').toString())
  if (pkg.name !== name || pkg.version !== version || pkg.private !== undefined && pkg.private !== false || pkg.scripts) throw new Error('Unexpected archive identity, private flag, or lifecycle scripts')
  const entry = Object.values(platforms).find(item => item.name === name)
  const files = name === core ? [...sdkFiles, 'package.json'] : ['package.json', 'LICENSE', 'dotenvx.node', entry.os === 'win32' ? 'dotenvx.exe' : 'dotenvx']
  const directories = name === core ? ['package', 'package/lib', 'package/bin', 'package/skills', 'package/skills/dotenvx'] : ['package']
  const listing = tar(archive).toString().split(/\r?\n/).filter(Boolean)
  if (listing.some(item => !files.map(file => `package/${file}`).includes(item) && !directories.includes(item.replace(/\/$/, '')))) throw new Error('Unexpected archive file, directory, or path')
  const modes = execFileSync('tar', ['-tvzf', archive], { encoding: 'utf8' }).split(/\r?\n/).filter(Boolean)
  if (modes.some(line => !/^[-d]/.test(line))) throw new Error('Archives must not contain links or special files')
  for (const file of files) {
    if (!listing.includes(`package/${file}`) || !tar(archive, file).length) throw new Error(`Missing or empty archive file: ${file}`)
  }
  if (name === core) {
    validatePackage(pkg)
    if (!equal(pkg.files, sdkFiles)) throw new Error('Core file allowlist differs from the release policy')
    if (root) for (const file of sdkFiles) {
      const archiveBytes = tar(archive, file)
      const sourceBytes = fs.readFileSync(path.join(root, file))
      // Git may normalize text line endings on Windows; binary assets never use this path.
      if (archiveBytes.toString().replaceAll('\r\n', '\n') !== sourceBytes.toString().replaceAll('\r\n', '\n')) throw new Error(`Core archive differs from checked-in source: ${file}`)
    }
  } else {
    for (const [key, expected] of Object.entries({ os: [entry.os], cpu: [entry.cpu], ...(entry.libc ? { libc: [entry.libc] } : {}) })) {
      if (!equal(pkg[key], expected)) throw new Error(`Unexpected ${key} for ${name}`)
    }
    if (!entry.libc && pkg.libc !== undefined || Object.keys(pkg.dependencies || {}).length || Object.keys(pkg.optionalDependencies || {}).length || pkg.bin || pkg.extensions) throw new Error('Unexpected platform dependencies, executable shims, or libc')
  }
  if (policy) {
    if (!equal(pkg.publishConfig, publishConfigFor(version)) || !equal(pkg.repository, repoInfo)) throw new Error('Archive must target the npm tag for its version, with provenance and the correct repository')
  }
  return { pkg, files }
}
function releaseManifest (root = sourceRoot, tag) {
  const pkg = readJson(path.join(root, 'package.json'))
  validatePackage(pkg)
  const data = readJson(path.join(root, 'release.json'))
  if (data.schema !== 1 || data.version !== pkg.version || data.tag !== `nodejs-v${pkg.version}` || tag && tag !== data.tag || !/^[0-9a-f]{40}$/.test(data.source_commit || '')) throw new Error('Release manifest/tag/source identity mismatch')
  if (!equal(Object.keys(data.packages || {}).sort(), names.slice().sort())) throw new Error('Release must contain exactly the eight allowlisted platforms and core')
  for (const name of names) {
    const item = data.packages[name]
    if (item.file !== filename(name, data.version) || !/^sha512-[A-Za-z0-9+/]{86}==$/.test(item.integrity || '')) throw new Error('Unexpected archive filename or integrity')
  }
  return data
}
function validateBundle (root = sourceRoot, directory = path.join(root, 'dist/rc'), tag) {
  const data = releaseManifest(root, tag)
  const files = fs.readdirSync(directory).sort()
  if (!equal(files, names.map(name => data.packages[name].file).sort())) throw new Error('Release must have exactly nine archives and no extra files')
  for (const name of names) {
    const archive = path.join(directory, data.packages[name].file)
    if (integrity(archive) !== data.packages[name].integrity) throw new Error(`Archive integrity mismatch: ${name}`)
    inspectArchive(archive, name, data.version, { root: name === core ? root : undefined })
  }
  return data
}
function download (root = sourceRoot, tag, run = execFileSync) {
  const data = releaseManifest(root, tag)
  const directory = path.join(root, 'dist/rc')
  fs.mkdirSync(path.dirname(directory), { recursive: true })
  const temporary = fs.mkdtempSync(path.join(path.dirname(directory), 'rc-download-'))
  try {
    run('gh', ['release', 'download', data.tag, '--repo', repository, '--pattern', '*.tgz', '--dir', temporary], { stdio: 'inherit' })
    validateBundle(root, temporary, tag)
    fs.rmSync(directory, { recursive: true, force: true })
    fs.renameSync(temporary, directory)
  } finally { fs.rmSync(temporary, { recursive: true, force: true }) }
}
function platformKey (platform = process.platform, arch = process.arch) {
  return `${platform}-${arch}` + (platform === 'linux' ? process.report.getReport().header.glibcVersionRuntime ? '-gnu' : '-musl' : '')
}
function restore (root = sourceRoot, directory = path.join(root, 'dist/rc'), key = platformKey()) {
  const data = validateBundle(root, directory)
  const entry = platforms[key]
  if (!entry) throw new Error('Unsupported test platform')
  const archive = path.join(directory, data.packages[entry.name].file)
  const { files } = inspectArchive(archive, entry.name, data.version)
  const destination = path.join(root, 'node_modules', entry.name)
  fs.rmSync(destination, { recursive: true, force: true })
  fs.mkdirSync(destination, { recursive: true })
  // Extract bytes to known paths; never let tar choose filesystem destinations.
  for (const file of files) fs.writeFileSync(path.join(destination, file), tar(archive, file), { mode: 0o755 })
  return { coreArchive: path.join(directory, data.packages[core].file), platformArchive: archive }
}
function assertPublishContext (env, pkg) {
  validatePackage(pkg)
  const tag = `nodejs-v${pkg.version}`
  const ref = `refs/tags/${tag}`
  const authorized = env.GITHUB_ACTIONS === 'true' && env.GITHUB_REPOSITORY === repository && env.GITHUB_REF === ref && env.RELEASE_TAG === tag && env.GITHUB_WORKFLOW_REF === `${repository}/.github/workflows/nodejs.yml@${ref}` &&
    (env.GITHUB_EVENT_NAME === 'push' || env.GITHUB_EVENT_NAME === 'workflow_dispatch' && env.PUBLISH === 'true')
  if (!authorized) throw new Error('Publication requires the matching nodejs-v tag and public nodejs.yml workflow; manual publication must run from that tag with publish=true')
}
function snapshotTags (read = view) {
  return Object.fromEntries(names.map(name => {
    const tags = read(name, 'dist-tags')
    if (!tags || typeof tags.latest !== 'string' || !tags.latest) throw new Error(`Cannot verify existing latest tag: ${name}`)
    return [name, { ...tags }]
  }))
}
function verifyTags (before, after, version, changed = new Set(), requireTag = false) {
  const tag = channel(version)
  for (const name of names) {
    const oldTags = { ...before[name] }
    const newTags = { ...after[name] }
    if (changed.has(name)) {
      if (requireTag ? newTags[tag] !== version : ![oldTags[tag], version].includes(newTags[tag])) throw new Error(`Unexpected ${tag} tag for ${name}`)
      delete oldTags[tag]; delete newTags[tag]
    }
    const sorted = tags => JSON.stringify(Object.entries(tags).sort(([a], [b]) => a.localeCompare(b)))
    if (sorted(oldTags) !== sorted(newTags)) throw new Error(`Unexpected npm tag change: ${name}; every tag except ${tag} must remain unchanged`)
  }
}
function validateExisting (name, version, item, metadata) {
  if (!metadata) return
  if (metadata.name !== name || metadata.version !== version || metadata.dist?.integrity !== item.integrity) throw new Error(`Existing release has different contents or identity: ${name}`)
  const entry = Object.values(platforms).find(entry => entry.name === name)
  if (entry) for (const [key, value] of Object.entries({ os: [entry.os], cpu: [entry.cpu], ...(entry.libc ? { libc: [entry.libc] } : {}) })) {
    if (!equal(metadata[key], value)) throw new Error(`Existing release has incorrect ${key}: ${name}`)
  }
}
async function publishBundle ({ root = sourceRoot, directory = path.join(root, 'dist/rc'), env = process.env, read = view, runNpm = npm } = {}) {
  assertPublishContext(env, readJson(path.join(root, 'package.json')))
  const data = validateBundle(root, directory, env.RELEASE_TAG)
  const tag = channel(data.version)
  const before = snapshotTags(read)
  const existing = {}
  // Every archive, registry tag, and existing package is checked BEFORE the first publish.
  for (const name of names) {
    existing[name] = read(`${name}@${data.version}`)
    validateExisting(name, data.version, data.packages[name], existing[name])
    const current = before[name][tag]
    if (current !== undefined) {
      if (newer(current, data.version)) throw new Error(`Refusing to move ${tag} backwards to an older release`)
      if (current === data.version && !existing[name]) throw new Error(`Registry ${tag} tag refers to a missing release`)
    }
    if (existing[name] && current !== data.version) throw new Error(`Existing release is not current ${tag}; refusing to retag an immutable release`)
  }
  const changed = new Set()
  for (const name of names) {
    verifyTags(before, snapshotTags(read), data.version, changed)
    if (existing[name]) continue
    const archive = path.join(directory, data.packages[name].file)
    // Revalidate immediately before the sole mutation path. No dist-tag command exists.
    validateBundle(root, directory, env.RELEASE_TAG)
    runNpm(['publish', archive, '--access', 'public', '--tag', tag, '--ignore-scripts', '--provenance', `--registry=${registry}`], { stdio: 'inherit' })
    changed.add(name)
  }
  // Including already-published matches makes retries read-only and verifies the whole result.
  verifyTags(before, snapshotTags(read), data.version, new Set(names))
  console.log(`Accepted all nine ${data.version} uploads under ${tag}; other tags are unchanged. Registry availability is checked separately`)
}

if (require.main === module) {
  const command = process.argv[2]
  Promise.resolve().then(() => {
    if (command === 'refuse-source-publish') throw new Error('Publish only the validated archives through the nodejs.yml workflow')
    if (command === 'manifest') return releaseManifest(sourceRoot, process.env.RELEASE_TAG)
    if (command === 'download') return download(sourceRoot, process.env.RELEASE_TAG)
    if (command === 'validate') return validateBundle(sourceRoot, path.join(sourceRoot, 'dist/rc'), process.env.RELEASE_TAG)
    if (command === 'restore') return restore()
    if (command === 'publish') return publishBundle()
    throw new Error('Use manifest, download, validate, restore, or publish')
  }).catch(error => { console.error(error.message); process.exitCode = 1 })
}
module.exports = { repository, registry, core, platforms, names, sdkFiles, channel, publishConfigFor, newer, repoInfo, sourceRoot, assertVersion, validatePackage, filename, integrity, inspectArchive, releaseManifest, validateBundle, download, restore, platformKey, assertPublishContext, snapshotTags, verifyTags, validateExisting, publishBundle }
