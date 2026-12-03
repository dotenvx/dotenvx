const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const { test } = require('node:test')
const { platforms } = require('../lib/platforms.cjs')
const pkg = require('../package.json')
const { resolveNativeFile } = require('../lib/native-package.cjs')

const root = path.resolve(__dirname, '..')

test('all exact-version optional dependencies match the platform table and lockfile filters', () => {
  const lock = require('../package-lock.json')
  assert.deepEqual(Object.keys(pkg.optionalDependencies).sort(), Object.values(platforms).map(entry => entry.name).sort())
  for (const entry of Object.values(platforms)) {
    assert.equal(pkg.optionalDependencies[entry.name], pkg.version)
    const locked = lock.packages[`node_modules/${entry.name}`]
    assert.equal(locked.version, pkg.version)
    assert.equal(locked.optional, true)
    assert.deepEqual(locked.os, [entry.os])
    assert.deepEqual(locked.cpu, [entry.cpu])
    assert.deepEqual(locked.libc, entry.libc ? [entry.libc] : undefined)
  }
})

test('version lifecycle keeps all native dependencies pinned', t => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'dotenvx-version-'))
  t.after(() => fs.rmSync(directory, { recursive: true, force: true }))
  for (const subdir of ['scripts', 'lib']) fs.mkdirSync(path.join(directory, subdir))
  for (const file of ['scripts/version.cjs', 'lib/platforms.cjs', 'package.json', 'package-lock.json']) fs.copyFileSync(path.join(root, file), path.join(directory, file))
  const bumped = { ...pkg, version: '0.4.42' }
  fs.writeFileSync(path.join(directory, 'package.json'), JSON.stringify(bumped))
  const result = spawnSync(process.execPath, [path.join(directory, 'scripts/version.cjs')], { encoding: 'utf8' })
  assert.equal(result.status, 0, result.stderr)
  const updated = JSON.parse(fs.readFileSync(path.join(directory, 'package.json'), 'utf8'))
  const lock = JSON.parse(fs.readFileSync(path.join(directory, 'package-lock.json'), 'utf8'))
  for (const name of Object.keys(pkg.optionalDependencies)) {
    assert.equal(updated.optionalDependencies[name], bumped.version)
    assert.equal(lock.packages[`node_modules/${name}`].version, bumped.version)
    assert.ok(lock.packages[`node_modules/${name}`].resolved.endsWith('-0.4.42.tgz'))
  }
})

test('unsupported platforms fail explicitly before attempting a native load', () => {
  assert.throws(() => resolveNativeFile('dotenvx.node', { platform: 'freebsd-ia32' }), /no native package for freebsd-ia32/)
})
