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

test('discovery skips npm wrappers and non-executable files, then selects the first standalone CLI', t => {
  const directory = fixture(t)
  const directories = ['shim', 'unusable', 'installed', 'later'].map(part => path.join(directory, part))
  for (const entry of directories) fs.mkdirSync(entry)
  fs.writeFileSync(path.join(directories[0], name), '#!/usr/bin/env node\nthrow new Error("recursive shim")\n', { mode: 0o755 })
  fs.mkdirSync(path.join(directories[1], name))
  for (const entry of directories.slice(2)) installNode(path.join(entry, name))
  const env = { PATH: directories.join(path.delimiter) }
  assert.equal(resolveCli({ env }), path.join(directories[2], name))
  assert.equal(resolveCli({ env: { ...env, DOTENVX_CLI: path.join(directory, 'custom cli') } }), path.join(directory, 'custom cli'))
})

test('fallback selects the packaged binary for the OS, architecture, and libc', t => {
  const root = fixture(t)
  fs.mkdirSync(path.join(root, 'native'))
  for (const file of ['dotenvx-cli-linux-arm64-musl', 'dotenvx-cli-linux-x64-gnu', 'dotenvx-cli-win32-x64.exe']) fs.writeFileSync(path.join(root, 'native', file), '')
  assert.equal(resolveCli({ env: {}, root, platform: 'linux', arch: 'arm64', libc: '-musl' }), path.join(root, 'native/dotenvx-cli-linux-arm64-musl'))
  assert.equal(resolveCli({ env: {}, root, platform: 'linux', arch: 'x64', libc: '-gnu' }), path.join(root, 'native/dotenvx-cli-linux-x64-gnu'))
  assert.equal(resolveCli({ env: {}, root, platform: 'win32', arch: 'x64' }), path.join(root, 'native/dotenvx-cli-win32-x64.exe'))
})

test('Windows discovery accepts Path and skips npm cmd wrappers', t => {
  const directory = fixture(t)
  installNode(path.join(directory, 'dotenvx.exe'))
  fs.writeFileSync(path.join(directory, 'dotenvx.cmd'), 'exit /b 99')
  assert.equal(resolveCli({ env: { Path: directory }, platform: 'win32' }), path.join(directory, 'dotenvx.exe'))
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

test('installed CLI errors do not fall back to the bundled CLI', t => {
  const directory = fixture(t)
  installNode(path.join(directory, name))
  const result = spawnSync(process.execPath, [launcher, '--not-a-supported-cli-option'], {
    env: { ...process.env, DOTENVX_CLI: '', PATH: directory }, encoding: 'utf8', timeout: 10000
  })
  assert.notEqual(result.status, 0)
  assert.match(result.stderr, /bad option/)
})

test('missing explicit CLI reports a useful error without falling back', t => {
  const directory = fixture(t)
  const result = spawnSync(process.execPath, [launcher, '--version'], {
    env: { ...process.env, DOTENVX_CLI: path.join(directory, 'missing') }, encoding: 'utf8', timeout: 10000
  })
  assert.equal(result.status, 1)
  assert.match(result.stderr, /Could not launch the dotenvx CLI/)
})

test('termination signals reach the selected CLI', { skip: process.platform === 'win32', timeout: 10000 }, async t => {
  const directory = fixture(t)
  installNode(path.join(directory, name))
  const child = spawn(process.execPath, [launcher, '-e', 'process.on("SIGTERM",()=>process.exit(42));console.log("ready");setInterval(()=>{},1000)'], {
    env: { ...process.env, DOTENVX_CLI: '', PATH: directory }, stdio: ['ignore', 'pipe', 'pipe']
  })
  t.after(() => child.kill('SIGKILL'))
  const exited = new Promise((resolve, reject) => {
    child.once('error', reject)
    child.once('exit', (code, signal) => resolve({ code, signal }))
  })
  await new Promise((resolve, reject) => {
    child.stdout.once('data', resolve)
    child.once('error', reject)
    child.once('exit', code => reject(new Error(`CLI exited before ready: ${code}`)))
  })
  child.kill('SIGTERM')
  assert.deepEqual(await exited, { code: 42, signal: null })
})
