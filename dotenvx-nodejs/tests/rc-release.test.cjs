const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { execFileSync } = require('node:child_process')
const { test, before, after } = require('node:test')
const release = require('../scripts/rc-release.cjs')
const { stage } = require('../scripts/stage-rc.cjs')
const actual = path.resolve(__dirname, '..')
let template

function pack (directory, destination) { execFileSync('tar', ['-czf', destination, '-C', directory, 'package']) }
function context (version = '3.0.0-rc5') {
  const ref = `refs/tags/nodejs-v${version}`
  return { GITHUB_ACTIONS: 'true', GITHUB_REPOSITORY: 'dotenvx/dotenvx', GITHUB_EVENT_NAME: 'push', GITHUB_REF: ref, RELEASE_TAG: `nodejs-v${version}`, GITHUB_WORKFLOW_REF: `dotenvx/dotenvx/.github/workflows/nodejs.yml@${ref}` }
}
function createTemplate () {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'dotenvx-rc-template-'))
  const root = path.join(base, 'dotenvx-nodejs')
  const source = path.join(base, 'source')
  const platformsDirectory = path.join(base, 'platforms')
  const output = path.join(base, 'archives')
  fs.mkdirSync(root); fs.mkdirSync(source); fs.mkdirSync(platformsDirectory)
  for (const file of release.sdkFiles) {
    fs.mkdirSync(path.dirname(path.join(source, file)), { recursive: true })
    fs.copyFileSync(path.join(actual, file), path.join(source, file))
  }
  for (const file of ['README.md', 'CHANGELOG.md', 'LICENSE']) fs.writeFileSync(path.join(base, file), `Root ${file}\n`)
  fs.mkdirSync(path.join(root, 'scripts'))
  fs.copyFileSync(path.join(actual, 'scripts/version.cjs'), path.join(root, 'scripts/version.cjs'))
  fs.copyFileSync(path.join(actual, 'package-lock.json'), path.join(root, 'package-lock.json'))
  const pkg = JSON.parse(fs.readFileSync(path.join(actual, 'package.json')))
  fs.writeFileSync(path.join(root, 'package.json'), JSON.stringify(pkg))
  const version = '3.0.0-rc5'
  const incoming = { ...pkg, version, private: true, optionalDependencies: Object.fromEntries(Object.values(release.platforms).map(entry => [entry.name, version])) }
  fs.writeFileSync(path.join(source, 'package.json'), JSON.stringify(incoming))
  for (const entry of Object.values(release.platforms)) {
    const parent = fs.mkdtempSync(path.join(base, 'native-')); const directory = path.join(parent, 'package'); fs.mkdirSync(directory)
    fs.writeFileSync(path.join(directory, 'package.json'), JSON.stringify({ name: entry.name, version, os: [entry.os], cpu: [entry.cpu], ...(entry.libc ? { libc: [entry.libc] } : {}), publishConfig: { tag: 'next', provenance: false } }))
    for (const file of ['LICENSE', 'dotenvx.node', entry.os === 'win32' ? 'dotenvx.exe' : 'dotenvx']) fs.writeFileSync(path.join(directory, file), `Fixture ${file}\n`)
    pack(parent, path.join(platformsDirectory, release.filename(entry.name, version)))
  }
  stage({ source, root, platformsDirectory, output, sourceCommit: 'a'.repeat(40) })
  return base
}
before(() => { template = createTemplate() })
after(() => fs.rmSync(template, { recursive: true, force: true, maxRetries: 10 }))
function fixture (t) {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'dotenvx-rc-test-'))
  fs.cpSync(template, base, { recursive: true })
  t.after(() => fs.promises.rm(base, { recursive: true, force: true, maxRetries: 10 }))
  return { base, root: path.join(base, 'dotenvx-nodejs'), directory: path.join(base, 'archives') }
}
function registryFixture (data) {
  const tags = Object.fromEntries(release.names.map(name => [name, { latest: '2.38.2', next: '3.0.0-rc4', stable: '2.37.0' }]))
  const versions = {}
  const calls = []
  const read = (spec, field) => {
    if (field === 'dist-tags') return { ...tags[spec] }
    return versions[spec] || null
  }
  const publish = args => {
    calls.push(args)
    const name = release.names.find(name => data.packages[name].file === path.basename(args[1]))
    assert.ok(name)
    assert.deepEqual(args.slice(2), ['--access', 'public', '--tag', 'next', '--ignore-scripts', '--provenance', `--registry=${release.registry}`])
    const entry = Object.values(release.platforms).find(item => item.name === name)
    versions[`${name}@${data.version}`] = { name, version: data.version, dist: { integrity: data.packages[name].integrity }, ...(entry ? { os: [entry.os], cpu: [entry.cpu], ...(entry.libc ? { libc: [entry.libc] } : {}) } : {}) }
    tags[name].next = data.version
  }
  return { tags, versions, calls, read, publish }
}
function execute (f, state, extra = {}) {
  return release.publishBundle({ ...f, env: context(), read: state.read, runNpm: state.publish, wait: () => assert.fail('unexpected propagation wait'), ...extra })
}

test('only exact 3.0.0 RC versions and exact dependencies can pass the release guard', () => {
  for (const version of ['3.0.0', '3.0.1-rc1', '4.0.0-rc0', '3.0.0-beta1', '3.0.0-rc01', '3.0.0-rc1+build', '3.0.0-rc1;echo nope', '3.0.0-rc']) assert.throws(() => release.assertRc(version), /RC-only/)
  for (const version of ['3.0.0-rc0', '3.0.0-rc5', '3.0.0-rc123']) release.assertRc(version)
  const pkg = JSON.parse(fs.readFileSync(path.join(template, 'dotenvx-nodejs/package.json')))
  for (const changed of [{ ...pkg, private: true }, { ...pkg, name: '@dotenvx/other' }, { ...pkg, dependencies: { unsafe: '*' } }, { ...pkg, optionalDependencies: { ...pkg.optionalDependencies, [release.names[0]]: '^3.0.0-rc5' } }]) assert.throws(() => release.validatePackage(changed))
})
test('publication requires the public workflow running on its exact RC tag, including manual retries', () => {
  const pkg = JSON.parse(fs.readFileSync(path.join(template, 'dotenvx-nodejs/package.json')))
  release.assertPublishContext(context(), pkg)
  release.assertPublishContext({ ...context(), GITHUB_EVENT_NAME: 'workflow_dispatch', PUBLISH: 'true' }, pkg)
  for (const changed of [{ GITHUB_REPOSITORY: 'example/build' }, { GITHUB_REF: 'refs/heads/main' }, { RELEASE_TAG: 'nodejs-v3.0.0' }, { GITHUB_ACTIONS: 'false' }, { GITHUB_WORKFLOW_REF: 'dotenvx/dotenvx/.github/workflows/other.yml@refs/tags/nodejs-v3.0.0-rc5' }, { GITHUB_EVENT_NAME: 'pull_request' }, { GITHUB_EVENT_NAME: 'workflow_dispatch', PUBLISH: 'false' }]) assert.throws(() => release.assertPublishContext({ ...context(), ...changed }, pkg), /matching nodejs-v RC tag/)
})
test('staging preserves root docs, excludes native binaries from core, and creates exactly nine verified immutable archives', t => {
  const f = fixture(t)
  const data = release.validateBundle(f.root, f.directory)
  assert.equal(release.names.length, 9)
  assert.equal(fs.readdirSync(f.directory).length, 9)
  for (const file of ['README.md', 'CHANGELOG.md']) assert.deepEqual(fs.readFileSync(path.join(f.base, file)), fs.readFileSync(path.join(f.root, file)))
  const archive = path.join(f.directory, data.packages[release.core].file)
  const listing = execFileSync('tar', ['-tzf', archive], { encoding: 'utf8' })
  assert.doesNotMatch(listing, /\.node|node_modules|scripts\/|tests\//)
  const pkg = JSON.parse(execFileSync('tar', ['-xOf', archive, 'package/package.json'], { encoding: 'utf8' }))
  assert.equal(pkg.private, undefined); assert.equal(pkg.scripts, undefined); assert.equal(pkg.devDependencies, undefined)
  assert.deepEqual(pkg.publishConfig, release.publishConfig)
})
test('corrupt, missing, extra, wrong-tag, and altered source releases fail before registry requests', async t => {
  const f = fixture(t); const data = release.releaseManifest(f.root)
  const file = path.join(f.directory, data.packages[release.names[0]].file)
  fs.appendFileSync(file, 'corrupt')
  await assert.rejects(release.publishBundle({ ...f, env: context(), read: () => assert.fail('must not query npm'), runNpm: () => assert.fail('must not publish') }), /integrity mismatch/)
  fs.copyFileSync(path.join(template, 'archives', path.basename(file)), file)
  fs.writeFileSync(path.join(f.directory, 'extra.tgz'), 'unexpected')
  assert.throws(() => release.validateBundle(f.root, f.directory), /exactly nine/)
  fs.unlinkSync(path.join(f.directory, 'extra.tgz'))
  fs.writeFileSync(path.join(f.root, 'index.cjs'), 'altered source')
  assert.throws(() => release.validateBundle(f.root, f.directory), /differs from checked-in source/)
  assert.throws(() => release.releaseManifest(f.root, 'nodejs-v3.0.0'), /mismatch/)
})
test('latest, wrong registry, lifecycle scripts, path traversal, and dependency substitutions in tarballs are rejected', t => {
  const f = fixture(t); const data = release.releaseManifest(f.root)
  const archive = path.join(f.directory, data.packages[release.core].file)
  const extraction = path.join(f.base, 'edited'); fs.mkdirSync(extraction)
  execFileSync('tar', ['-xzf', archive, '-C', extraction])
  const manifestFile = path.join(extraction, 'package/package.json')
  const original = JSON.parse(fs.readFileSync(manifestFile))
  for (const patch of [{ publishConfig: { ...original.publishConfig, tag: 'latest' } }, { publishConfig: { ...original.publishConfig, registry: 'https://example.invalid' } }, { scripts: { prepublishOnly: 'unsafe' } }, { optionalDependencies: {} }, { version: '3.0.0' }]) {
    fs.writeFileSync(manifestFile, JSON.stringify({ ...original, ...patch })); pack(extraction, archive)
    assert.throws(() => release.inspectArchive(archive, release.core, data.version))
  }
  fs.writeFileSync(manifestFile, JSON.stringify(original))
  fs.writeFileSync(path.join(extraction, 'package/.env'), 'fixture-not-a-secret'); pack(extraction, archive)
  assert.throws(() => release.inspectArchive(archive, release.core, data.version), /Unexpected archive file/)
})
test('all nine packages publish under next, platforms first and core last; matching retries make no writes', async t => {
  const f = fixture(t); const data = release.releaseManifest(f.root); const state = registryFixture(data)
  const before = JSON.parse(JSON.stringify(state.tags))
  await execute(f, state)
  assert.equal(state.calls.length, 9)
  assert.equal(path.basename(state.calls.at(-1)[1]), data.packages[release.core].file)
  for (const name of release.names) {
    assert.equal(state.tags[name].latest, before[name].latest)
    assert.equal(state.tags[name].stable, before[name].stable)
    assert.equal(state.tags[name].next, data.version)
  }
  state.calls.length = 0
  await execute(f, state)
  assert.equal(state.calls.length, 0)
})
test('a conflicting existing core, registry error, missing latest, or newer RC blocks every mutation', async t => {
  const f = fixture(t); const data = release.releaseManifest(f.root)
  for (const mode of ['conflict', 'registry', 'latest', 'rollback']) {
    const state = registryFixture(data)
    if (mode === 'conflict') state.versions[`${release.core}@${data.version}`] = { name: release.core, version: data.version, dist: { integrity: 'different' } }
    if (mode === 'latest') delete state.tags[release.names[0]].latest
    if (mode === 'rollback') state.tags[release.names[0]].next = '3.0.0-rc6'
    await assert.rejects(execute(f, state, mode === 'registry' ? { read: () => { throw new Error('registry unavailable') } } : {}))
    assert.equal(state.calls.length, 0)
  }
})
test('an unrelated tag change during publication stops further writes; partial publication can resume safely', async t => {
  const f = fixture(t); const data = release.releaseManifest(f.root); const state = registryFixture(data)
  let count = 0
  await assert.rejects(execute(f, state, { runNpm: args => { state.publish(args); if (++count === 1) state.tags[release.core].latest = '2.38.3' } }), /latest and every other tag/)
  assert.equal(state.calls.length, 1)
  state.tags[release.core].latest = '2.38.2'
  state.calls.length = 0
  await execute(f, state)
  assert.equal(state.calls.length, 8)
  assert.equal(state.tags[release.core].latest, '2.38.2')
})
test('download and restore use only verified archives and never mutate the registry', t => {
  const f = fixture(t); const data = release.releaseManifest(f.root)
  release.download(f.root, data.tag, (program, args) => {
    assert.equal(program, 'gh'); assert.deepEqual(args.slice(0, 7), ['release', 'download', data.tag, '--repo', 'dotenvx/dotenvx', '--pattern', '*.tgz'])
    for (const file of fs.readdirSync(f.directory)) fs.copyFileSync(path.join(f.directory, file), path.join(args.at(-1), file))
  })
  const files = release.restore(f.root, path.join(f.root, 'dist/rc'), 'darwin-arm64')
  assert.ok(fs.existsSync(files.coreArchive)); assert.ok(fs.existsSync(files.platformArchive))
  assert.equal(fs.readFileSync(path.join(f.root, 'node_modules/@dotenvx/dotenvx-darwin-arm64/dotenvx.node'), 'utf8'), 'Fixture dotenvx.node\n')
})


test('the public workflow grants publish credentials only after every RC test succeeds', () => {
  const workflow = fs.readFileSync(path.join(actual, '../.github/workflows/nodejs.yml'), 'utf8').replaceAll('\r\n', '\n')
  const publish = workflow.split('\n  publish:\n')[1]
  assert.ok(publish)
  assert.match(publish, /needs: \[guards, prepare, test\]/)
  assert.match(publish, /environment: release/)
  assert.match(publish, /concurrency: dotenvx-nodejs-rc-publish/)
  assert.equal((workflow.match(/id-token: write/g) || []).length, 1)
  assert.doesNotMatch(workflow.split('\n  publish:\n')[0], /id-token: write/)
  assert.doesNotMatch(workflow, /continue-on-error|always\(\)|secrets\.NPM|npm publish|npm dist-tag/)
  const condition = publish.match(/^    if: (.+)$/m)[1]
  const vm = require('node:vm')
  function runs (results, event = 'push', ref = 'refs/tags/nodejs-v3.0.0-rc5', inputs = {}, cancelled = false) {
    // GitHub implicitly adds success() when an if expression has no status function.
    const success = !cancelled && results.every(result => result === 'success')
    return success && vm.runInNewContext(condition, { github: { event_name: event, ref }, inputs, startsWith: (value, prefix) => value.startsWith(prefix) })
  }
  assert.equal(runs(['success', 'success', 'success']), true)
  for (let job = 0; job < 3; job++) for (const result of ['failure', 'skipped', 'cancelled']) {
    const results = ['success', 'success', 'success']; results[job] = result
    assert.equal(runs(results), false)
  }
  assert.equal(runs(['success', 'success', 'success'], 'push', 'refs/tags/nodejs-v3.0.0-rc5', {}, true), false)
  for (const ref of ['refs/heads/main', 'refs/tags/nodejs-v3.0.0', 'refs/tags/nodejs-v3.0.0-beta1']) assert.equal(runs(['success'], 'push', ref), false)
  assert.equal(runs(['success'], 'pull_request'), false)
  assert.equal(runs(['success'], 'workflow_dispatch', undefined, { publish: false }), false)
  assert.equal(runs(['success'], 'workflow_dispatch', undefined, { publish: true }), true)
  // The separate runtime context guard also checks the exact tag on manual publication.
})

test('stable input cannot change the staged SDK and direct source publication always fails', t => {
  const f = fixture(t)
  const source = path.join(f.base, 'source')
  const pkg = JSON.parse(fs.readFileSync(path.join(source, 'package.json')))
  pkg.version = '3.0.0'
  fs.writeFileSync(path.join(source, 'package.json'), JSON.stringify(pkg))
  const before = fs.readFileSync(path.join(f.root, 'package.json'))
  assert.throws(() => stage({ source, root: f.root, platformsDirectory: path.join(f.base, 'platforms'), output: path.join(f.base, 'stable-output'), sourceCommit: 'a'.repeat(40) }), /RC-only/)
  assert.deepEqual(fs.readFileSync(path.join(f.root, 'package.json')), before)
  assert.equal(fs.existsSync(path.join(f.base, 'stable-output')), false)
  assert.throws(() => execFileSync(process.execPath, [path.join(actual, 'scripts/rc-release.cjs'), 'refuse-source-publish'], { stdio: 'pipe' }), /Publish only the validated RC archives/)
})


test('all nine accepted uploads finish even while npm still serves stale metadata and tags', async t => {
  const f = fixture(t); const data = release.releaseManifest(f.root); const state = registryFixture(data)
  const tags = JSON.parse(JSON.stringify(state.tags)); let reads = 0
  await execute(f, state, {
    read: (spec, field) => {
      reads++
      if (field === 'dist-tags') return tags[spec]
      assert.equal(state.calls.length, 0, 'version metadata is only read before publication')
      return null
    },
    runNpm: args => state.calls.push(args)
  })
  assert.equal(state.calls.length, 9)
  assert.ok(reads < 120, 'registry reads stay bounded independently of propagation delay')
})
