const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { spawn, spawnSync } = require('node:child_process')
const { test } = require('node:test')
const { resolveCli } = require('../lib/cli.cjs')

const launcher = path.resolve(__dirname, '../bin/dotenvx.cjs')
const name = process.platform === 'win32' ? 'dotenvx.exe' : 'dotenvx'

function installNode (file) {
  if (process.platform === 'win32') fs.copyFileSync(process.execPath, file)
  else fs.symlinkSync(process.execPath, file)
}

function fixture (t) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'dotenvx cli '))
  // Windows can retain executable handles briefly after a child exits.
  // Async removal lets pending handles close between bounded retries.
  t.after(() => fs.promises.rm(directory, {
    recursive: true,
    force: true,
    maxRetries: 10,
    retryDelay: 100
  }))
  return directory
}

test('fallback selects the packaged binary for the OS, architecture, and libc', t => {
  const root = fixture(t)
  fs.mkdirSync(path.join(root, 'native'))
  for (const file of ['dotenvx-cli-linux-arm64-musl', 'dotenvx-cli-linux-x64-gnu', 'dotenvx-cli-win32-x64.exe']) fs.writeFileSync(path.join(root, 'native', file), '')
  assert.equal(resolveCli({ env: {}, root, platform: 'linux', arch: 'arm64', libc: '-musl' }), path.join(root, 'native/dotenvx-cli-linux-arm64-musl'))
  assert.equal(resolveCli({ env: {}, root, platform: 'linux', arch: 'x64', libc: '-gnu' }), path.join(root, 'native/dotenvx-cli-linux-x64-gnu'))
  assert.equal(resolveCli({ env: {}, root, platform: 'win32', arch: 'x64' }), path.join(root, 'native/dotenvx-cli-win32-x64.exe'))
})

test('installed CLI receives arguments literally, stdin, cwd, environment, and exit status', t => {
  const directory = fixture(t)
  installNode(path.join(directory, name))
  const args = ['armor', 'custom-command', '--flag=space ; $HOME', '*.env']
  const source = 'console.log(JSON.stringify({args:process.argv.slice(1),cwd:process.cwd(),env:process.env.CLI_TEST,input:require("fs").readFileSync(0,"utf8")}));process.exit(37)'
  const result = spawnSync(process.execPath, [launcher, '-e', source, '--', ...args], {
    cwd: directory,
    env: { ...process.env, DOTENVX_CLI: '', PATH: directory, CLI_TEST: 'preserved' },
    input: 'terminal input', encoding: 'utf8', timeout: 10000
  })
  assert.ifError(result.error)
  assert.equal(result.status, 37, result.stderr)
  assert.deepEqual(JSON.parse(result.stdout), { args, cwd: fs.realpathSync(directory), env: 'preserved', input: 'terminal input' })
})

