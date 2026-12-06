const isReleaseVersion = value => /^(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:-[0-9A-Za-z.-]+)?$/.test(value)
const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { execFileSync } = require('node:child_process')

// Use only the supplied public installation, never binaries from the checkout.
const [version, executable, ...prefix] = process.argv.slice(2)
assert.ok(isReleaseVersion(version), 'Use an exact release version')
assert.ok(executable, 'Supply the installed CLI or package runner')
const cwd = fs.mkdtempSync(path.join(os.tmpdir(), 'forge-postrelease-'))
const env = { ...process.env, DOTENVX_NO_TELEMETRY: 'true', DOTENVX_NO_ARMOR: 'true' }
delete env.FORGE_POSTRELEASE_VALUE
delete env.DOTENVX_CLI
// Published wrappers prefer a standalone dotenvx on PATH. Exclude existing
// installs so they cannot silently satisfy a public-package check.
const runtime = path.join(cwd, 'runtime')
fs.mkdirSync(runtime)
const node = path.join(runtime, process.platform === 'win32' ? 'node.exe' : 'node')
if (process.platform === 'win32') fs.copyFileSync(process.execPath, node)
else fs.symlinkSync(process.execPath, node)
for (const key of Object.keys(env)) {
  if (key.toLowerCase() === 'path') delete env[key]
}
env.PATH = runtime
const run = args => execFileSync(executable, [...prefix, ...args], {
  cwd, env, encoding: 'utf8', timeout: 120000, stdio: ['ignore', 'pipe', 'inherit']
}).trim()

try {
  fs.writeFileSync(path.join(cwd, '.env'), 'FORGE_POSTRELEASE_VALUE=published-install\n')
  const print = [process.execPath, '-e', 'console.log(process.env.FORGE_POSTRELEASE_VALUE)']
  assert.equal(run(['--version']), version, 'Installed version must match the requested release')
  assert.equal(run(['get', 'FORGE_POSTRELEASE_VALUE']), 'published-install', 'get')
  assert.equal(run(['run', '--quiet', '--', ...print]), 'published-install', 'run')
  assert.equal(run(['run', '--quiet', '--', executable, ...prefix, 'run', '--quiet', '--', ...print]), 'published-install', 'nested run')
  console.log(`Public installation checks passed for ${version}`)
} finally {
  fs.rmSync(cwd, { recursive: true, force: true })
}
