#!/usr/bin/env node
const { spawn } = require('node:child_process')
const { resolveCli } = require('../lib/cli.cjs')
const { currentPlatform } = require('../lib/platforms.cjs')

let binary
try {
  binary = resolveCli()
} catch (error) {
  console.error(error.message)
  process.exit(1)
}

const child = spawn(binary, process.argv.slice(2), { stdio: 'inherit' })
const signals = process.platform === 'win32' ? ['SIGINT', 'SIGTERM'] : ['SIGINT', 'SIGTERM', 'SIGHUP']
const handlers = new Map(signals.map(signal => [signal, () => child.kill(signal)]))
for (const [signal, handler] of handlers) process.on(signal, handler)
const cleanup = () => {
  for (const [signal, handler] of handlers) process.removeListener(signal, handler)
}

child.on('error', error => {
  cleanup()
  console.error(`Could not launch the dotenvx CLI for ${currentPlatform()}: ${error.message}`)
  console.error('Reinstall @dotenvx/dotenvx with its native files included.')
  console.error('To use a standalone installation, set DOTENVX_CLI to the absolute path of its executable.')
  process.exitCode = 1
})
child.on('exit', (code, signal) => {
  cleanup()
  if (signal) process.kill(process.pid, signal)
  else process.exitCode = code
})
