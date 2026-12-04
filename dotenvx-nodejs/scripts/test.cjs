const { readdirSync } = require('node:fs')
const path = require('node:path')
const { spawnSync } = require('node:child_process')

// Pass filenames directly: Windows shells and Node 20 do not expand globs.
const directory = path.resolve(__dirname, '../tests')
const files = readdirSync(directory).filter(file => file.endsWith('.test.cjs')).sort()
if (!files.length) throw new Error('No SDK test files found')
const result = spawnSync(process.execPath, ['--test', ...process.argv.slice(2), ...files.map(file => path.join(directory, file))], { stdio: 'inherit' })
if (result.error) throw result.error
process.exitCode = result.status ?? 1
