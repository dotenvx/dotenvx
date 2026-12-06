const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const os = require('node:os')
const { execFileSync } = require('node:child_process')
const { gzipSync } = require('node:zlib')
const { test, before, after } = require('node:test')
const r = require('../scripts/release.cjs')
let template
before(() => {
  template = fs.mkdtempSync(path.join(os.tmpdir(), 'next-env-policy-'))
  const source = path.join(template, 'source'), directory = path.join(template, 'snapshot'), binaries = path.join(template, 'built')
  for (const target of [source, directory]) {
    fs.mkdirSync(path.join(target, 'tests/fixtures'), { recursive: true })
    for (const file of [...r.sourceFiles, 'package.json', 'package-lock.json', 'tests/load-env-config.test.cjs', 'tests/fixtures/mlkem768.json']) fs.copyFileSync(path.join(r.root, file), path.join(target, file))
  }
  const pkg = JSON.parse(fs.readFileSync(path.join(source, 'package.json'))); pkg.version = '3.1.8'
  fs.writeFileSync(path.join(source, 'package.json'), JSON.stringify(pkg))
  fs.mkdirSync(binaries)
  const embedded = {}
  for (const platform of r.platforms) { const data = Buffer.from('Fixture ' + platform); fs.writeFileSync(path.join(binaries, `dotenvx-${platform}.node`), data); embedded[platform] = gzipSync(data).toString('base64') }
  fs.writeFileSync(path.join(binaries, 'index.cjs'), Buffer.concat([Buffer.from(`const dotenvxEmbeddedAddons = ${JSON.stringify(embedded)};\n`), Buffer.from(r.compiledBody(source))]))
  r.stage({ source, tests: path.join(source, 'tests/load-env-config.test.cjs'), binaries, sourceCommit: 'a'.repeat(40), directory, output: path.join(directory, 'artifacts') })
})
after(() => fs.rmSync(template, { recursive: true, force: true, maxRetries: 10 }))
function fixture(t) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'next-env-test-'))
  fs.cpSync(path.join(template, 'snapshot'), directory, { recursive: true })
  t.after(() => fs.promises.rm(directory, { recursive: true, force: true, maxRetries: 10 }))
  return directory
}
function context() {
  const ref = 'refs/tags/next-env-v3.1.8'
  return { GITHUB_ACTIONS: 'true', GITHUB_REPOSITORY: 'dotenvx/dotenvx', GITHUB_EVENT_NAME: 'push', GITHUB_REF: ref, RELEASE_TAG: 'next-env-v3.1.8', GITHUB_WORKFLOW_REF: `dotenvx/dotenvx/.github/workflows/next-env.yml@${ref}` }
}
function registry(directory) {
  let tags = { latest: '3.1.7', next: '4.0.0-beta1' }, existing = null
  const calls = []
  return {
    calls, read: (spec, field) => field === 'dist-tags' ? { ...tags } : existing,
    write: args => { calls.push(args); assert.deepEqual(args.slice(2), ['--access', 'public', '--tag', 'latest', '--ignore-scripts', '--provenance', '--registry=https://registry.npmjs.org']); tags.latest = '3.1.8'; existing = { name: r.name, version: '3.1.8', dist: { integrity: r.hash(path.join(directory, 'artifacts', r.filename('3.1.8'))) } } },
    changeTags: patch => { tags = { ...tags, ...patch } }, setExisting: data => { existing = data }
  }
}
function publish(directory, state, extra = {}) { return r.publish({ directory, env: context(), read: state.read, runNpm: state.write, wait: () => assert.fail('unexpected propagation wait'), ...extra }) }

test('staging produces only one verified next-env archive and keeps binaries outside Git source', t => {
  const directory = fixture(t)
  const archive = path.join(directory, 'artifacts', r.filename('3.1.8'))
  const data = r.verify(archive, directory)
  assert.equal(data.tag, 'next-env-v3.1.8')
  assert.equal(fs.existsSync(path.join(directory, 'dist')), false)
  assert.deepEqual(fs.readdirSync(path.join(directory, 'artifacts')), [r.filename('3.1.8')])
  const pkg = r.inspect(archive, '3.1.8').pkg
  assert.equal(pkg.name, '@dotenvx/next-env'); assert.equal(pkg.scripts, undefined); assert.equal(pkg.private, undefined)
  assert.deepEqual(pkg.publishConfig, r.publishConfig)
  assert.equal(pkg.repository.directory, 'next-env')
})
test('source, manifest, tarball, wrong-tag, and embedded native substitutions fail closed', t => {
  const directory = fixture(t)
  const archive = path.join(directory, 'artifacts', r.filename('3.1.8'))
  assert.throws(() => r.verify(archive, directory, 'next-env-v9.9.9'), /manifest mismatch/)
  const original = fs.readFileSync(path.join(directory, 'index.cjs'))
  fs.appendFileSync(path.join(directory, 'index.cjs'), 'changed')
  assert.throws(() => r.verify(archive, directory), /manifest mismatch/)
  fs.writeFileSync(path.join(directory, 'index.cjs'), original)
  fs.appendFileSync(archive, 'changed')
  assert.throws(() => r.verify(archive, directory), /integrity mismatch/)
  const data = r.inspect(path.join(template, 'snapshot/artifacts', r.filename('3.1.8')), '3.1.8')
  assert.throws(() => r.bundle(data.contents['dist/index.cjs'], { ...data.binaries, 'linux-x64': Buffer.from('bad') }))
})
test('only the exact public workflow/tag can publish, including explicit manual retries', () => {
  const pkg = { version: '3.1.8' }
  r.assertContext(context(), pkg)
  r.assertContext({ ...context(), GITHUB_EVENT_NAME: 'workflow_dispatch', PUBLISH: 'true' }, pkg)
  for (const patch of [{ GITHUB_REF: 'refs/heads/main' }, { GITHUB_REPOSITORY: 'example/build' }, { GITHUB_EVENT_NAME: 'pull_request' }, { RELEASE_TAG: 'v3.1.8' }, { GITHUB_WORKFLOW_REF: 'other.yml' }, { GITHUB_EVENT_NAME: 'workflow_dispatch', PUBLISH: 'false' }]) assert.throws(() => r.assertContext({ ...context(), ...patch }, pkg))
})
test('publication updates only next-env latest and matching retries are read-only', async t => {
  const directory = fixture(t), state = registry(directory)
  await publish(directory, state)
  assert.equal(state.calls.length, 1)
  assert.equal(state.read(r.name, 'dist-tags').next, '4.0.0-beta1')
  await publish(directory, state)
  assert.equal(state.calls.length, 1)
})
test('conflicting versions, rollback, unavailable registry, missing latest and unapproved runs prevent writes', async t => {
  const directory = fixture(t)
  for (const mode of ['conflict', 'rollback', 'registry', 'latest', 'missing-version', 'branch']) {
    const state = registry(directory)
    if (mode === 'conflict') state.setExisting({ name: r.name, version: '3.1.8', dist: { integrity: 'different' } })
    if (mode === 'rollback') state.changeTags({ latest: '3.2.0' })
    if (mode === 'latest') state.changeTags({ latest: undefined })
    if (mode === 'missing-version') state.changeTags({ latest: '3.1.8' })
    const extra = mode === 'registry' ? { read: () => { throw new Error('offline') } } : mode === 'branch' ? { env: { ...context(), GITHUB_REF: 'refs/heads/main' } } : {}
    await assert.rejects(publish(directory, state, extra))
    assert.equal(state.calls.length, 0)
  }
})
test('bootstrap snapshots without a source manifest cannot authorize publication', async t => {
  const directory = fixture(t), state = registry(directory)
  fs.unlinkSync(path.join(directory, 'release.json'))
  await assert.rejects(publish(directory, state))
  assert.equal(state.calls.length, 0)
})
test('equivalent gzip encodings reuse the immutable archive; changed JavaScript or native bytes cannot', t => {
  const directory = fixture(t), binaries = path.join(template, 'built')
  const altered = path.join(directory, 'rebuilt'); fs.mkdirSync(altered)
  const embedded = {}
  for (const platform of r.platforms) { const bytes = fs.readFileSync(path.join(binaries, `dotenvx-${platform}.node`)); fs.writeFileSync(path.join(altered, `dotenvx-${platform}.node`), bytes); embedded[platform] = gzipSync(bytes, { level: 1 }).toString('base64') }
  fs.writeFileSync(path.join(altered, 'index.cjs'), Buffer.concat([Buffer.from(`const dotenvxEmbeddedAddons = ${JSON.stringify(embedded)};\n`), Buffer.from(r.compiledBody(path.join(template, 'source')))]))
  const existing = path.join(directory, 'artifacts', r.filename('3.1.8')), before = r.hash(existing)
  r.stage({ source: path.join(template, 'source'), tests: path.join(template, 'source/tests/load-env-config.test.cjs'), binaries: altered, sourceCommit: 'a'.repeat(40), directory, output: path.join(directory, 'retry'), existing })
  assert.equal(r.hash(path.join(directory, 'retry', r.filename('3.1.8'))), before)
  fs.appendFileSync(path.join(altered, 'index.cjs'), 'changed code')
  assert.throws(() => r.stage({ source: path.join(template, 'source'), tests: path.join(template, 'source/tests/load-env-config.test.cjs'), binaries: altered, sourceCommit: 'a'.repeat(40), directory, output: path.join(directory, 'bad'), existing }), /differs from source/)
})
test('public publication needs all five platforms and explicit opt-in on manual runs', () => {
  const workflow = fs.readFileSync(path.join(r.root, '../.github/workflows/next-env.yml'), 'utf8').replaceAll('\r\n', '\n')
  const publication = workflow.split('\n  publish:\n')[1]
  assert.match(publication, /needs: \[validate, test\]/)
  assert.match(publication, /environment: release/)
  assert.match(publication, /inputs.publish == true/)
  assert.doesNotMatch(workflow, /always\(\)|continue-on-error|NPM_TOKEN/)
  assert.equal(workflow.split('\n  publish:\n')[0].includes('id-token: write'), false)
  for (const runner of ['ubuntu-24.04', 'ubuntu-24.04-arm', 'macos-15-intel', 'macos-15', 'windows-2022']) assert.ok(workflow.includes(runner))
  assert.match(workflow, /node: \[20, 24\]/)
})


test('an accepted upload finishes while npm metadata and latest still lag', async t => {
  const directory = fixture(t), state = registry(directory)
  let reads = 0
  await publish(directory, state, {
    read: (spec, field) => {
      reads++
      if (field === 'dist-tags') return { latest: '3.1.7' }
      assert.equal(state.calls.length, 0)
      return null
    },
    runNpm: args => state.calls.push(args)
  })
  assert.equal(state.calls.length, 1)
  assert.equal(reads, 4)
})
