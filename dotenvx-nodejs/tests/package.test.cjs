const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const { test } = require('node:test')

const root = path.resolve(__dirname, '..')
const packageRoot = root
const { platforms, currentPlatform } = require('../lib/platforms.cjs')
const { packagePlatform } = require('../scripts/package-platform.cjs')
const { validateArtifact } = require('../scripts/check-package.cjs')
const npm = process.platform === 'win32' ? 'npm.cmd' : 'npm'

function run (program, args, cwd, env = process.env) {
  const result = spawnSync(program, args, { cwd, env, encoding: 'utf8', timeout: 60000, shell: process.platform === 'win32' && program === npm })
  assert.ifError(result.error)
  assert.equal(result.status, 0, result.stdout + result.stderr)
  return result
}

test('packed SDK installs without lifecycle scripts and exposes CJS, ESM, preload, and TypeScript entry points', t => {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), 'dotenvx-nodejs-package-'))
  t.after(() => fs.rmSync(cwd, { recursive: true, force: true }))
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('DOTENV') && name !== 'NODE_OPTIONS'))
  env.npm_config_cache = path.join(cwd, 'npm-cache')
  env.DOTENV_QUIET = 'true'
  env.DOTENVX_NO_TELEMETRY = 'true'
  const platformArchive = process.env.DOTENVX_TEST_PLATFORM_ARCHIVE
  const publishedPlatforms = !platformArchive && (process.env.DOTENVX_TEST_PUBLISHED_PLATFORMS === 'true' || !fs.existsSync(path.join(packageRoot, 'native')))
  const archive = process.env.DOTENVX_TEST_CORE_ARCHIVE
  const packed = JSON.parse(run(npm, ['pack', ...(archive ? [archive] : []), '--ignore-scripts', '--json', '--pack-destination', cwd], packageRoot, env).stdout)[0]
  const files = packed.files.map(file => file.path)
  assert.ok(files.includes('CHANGELOG.md'))
  assert.ok(files.includes('index.cjs'))
  assert.ok(files.includes('index.mjs'))
  assert.ok(files.includes('index.d.ts'))
  assert.ok(files.includes('bin/dotenvx.cjs'))
  assert.ok(!files.some(file => file.startsWith('native/') || file.endsWith('.node')))
  const platform = currentPlatform()
  let nativePacked
  if (!publishedPlatforms) {
    const nativeDirectory = platformArchive || packagePlatform({ output: path.join(cwd, 'packages') })
    nativePacked = JSON.parse(run(npm, ['pack', nativeDirectory, '--ignore-scripts', '--json', '--pack-destination', cwd], packageRoot, env).stdout)[0]
    assert.ok(nativePacked.files.some(file => file.path === 'dotenvx.node'))
    const executableFile = nativePacked.files.find(file => file.path === (process.platform === 'win32' ? 'dotenvx.exe' : 'dotenvx'))
    assert.ok(executableFile)
    if (process.platform !== 'win32') assert.ok(executableFile.mode & 0o111)
    const nativeManifest = platformArchive ? JSON.parse(require('node:child_process').execFileSync('tar', ['-xOf', platformArchive, 'package/package.json'], { encoding: 'utf8' })) : JSON.parse(fs.readFileSync(path.join(nativeDirectory, 'package.json'), 'utf8'))
    validateArtifact(path.join(cwd, nativePacked.filename), platforms[platform])
    assert.throws(() => validateArtifact(path.join(cwd, nativePacked.filename), { ...platforms[platform], cpu: 'unsupported' }), /unexpected cpu/)
    assert.equal(nativeManifest.name, platforms[platform].name)
    assert.deepEqual(nativeManifest.os, [process.platform])
    assert.deepEqual(nativeManifest.cpu, [process.arch])
    assert.equal(nativeManifest.version, require('../package.json').version)
  }
  assert.ok(!files.some(file => file.startsWith('target/') || file.startsWith('src/') || file.endsWith('.env')))
  const project = path.join(cwd, 'app')
  fs.mkdirSync(project)
  fs.writeFileSync(path.join(project, 'package.json'), JSON.stringify({ private: true, type: 'module' }))
  run(npm, ['install', ...(!publishedPlatforms ? ['--offline'] : []), '--ignore-scripts', '--include=optional', '--no-audit', '--no-fund', path.join(cwd, packed.filename), ...(nativePacked ? [path.join(cwd, nativePacked.filename)] : [])], project, env)
  fs.writeFileSync(path.join(project, '.env'), 'HELLO=World\n')
  fs.writeFileSync(path.join(project, 'custom.env'), 'HELLO=Custom\n')

  // Only expose npm's own shim on PATH: it must be skipped in favor of the
  // packaged default CLI, without an external installation or lifecycle scripts.
  const cliEnv = { ...env, DOTENVX_CLI: '', PATH: path.join(project, 'node_modules/.bin') }
  const cli = path.join(project, 'node_modules/@dotenvx/dotenvx/bin/dotenvx.cjs')
  assert.equal(run(process.execPath, [cli, 'get', 'HELLO'], project, cliEnv).stdout.trim(), 'World')
  const info = JSON.parse(run(process.execPath, [cli, 'info'], project, cliEnv).stdout)
  assert.equal(info.build, 'default')
  run(process.execPath, [cli, 'encrypt'], project, cliEnv)
  assert.match(fs.readFileSync(path.join(project, '.env'), 'utf8'), /DOTENV-CIPHERTEXT/)
  assert.equal(run(process.execPath, [cli, 'get', 'HELLO'], project, cliEnv).stdout.trim(), 'World')
  // Restore plaintext for the SDK's existing entry-point checks below.
  fs.writeFileSync(path.join(project, '.env'), 'HELLO=World\n')

  // npm exec (also used by npx) and npm scripts must both delegate to an
  // installed binary after skipping npm's injected node_modules/.bin entries.
  const standalone = path.join(cwd, 'standalone')
  fs.mkdirSync(standalone)
  const installedCli = path.join(standalone, process.platform === 'win32' ? 'dotenvx.exe' : 'dotenvx')
  if (process.platform === 'win32') fs.copyFileSync(process.execPath, installedCli)
  else fs.symlinkSync(process.execPath, installedCli)
  const installedEnv = { ...env, DOTENVX_CLI: '', PATH: standalone + path.delimiter + process.env.PATH }
  const omitted = path.join(cwd, 'without-optional')
  fs.mkdirSync(omitted)
  fs.writeFileSync(path.join(omitted, 'package.json'), '{"private":true}')
  run(npm, ['install', '--offline', '--omit=optional', '--ignore-scripts', '--no-audit', '--no-fund', path.join(cwd, packed.filename)], omitted, env)
  const omittedCli = path.join(omitted, 'node_modules/@dotenvx/dotenvx/bin/dotenvx.cjs')
  assert.equal(run(process.execPath, [omittedCli, '-e', 'console.log("standalone without optional")'], omitted, installedEnv).stdout.trim(), 'standalone without optional')
  const missing = spawnSync(process.execPath, [omittedCli, '--version'], { cwd: omitted, env: cliEnv, encoding: 'utf8', timeout: 10000 })
  assert.equal(missing.status, 1)
  assert.match(missing.stderr, /optional dependencies enabled/)
  const missingSdk = spawnSync(process.execPath, ['-e', 'require("@dotenvx/dotenvx")'], { cwd: omitted, env: cliEnv, encoding: 'utf8', timeout: 10000 })
  assert.notEqual(missingSdk.status, 0)
  assert.match(missingSdk.stderr, /optional dependencies enabled/)
  fs.writeFileSync(path.join(project, 'installed-cli.cjs'), 'console.log("installed CLI")')
  assert.equal(run(npm, ['exec', '--offline', '--', 'dotenvx', 'installed-cli.cjs'], project, installedEnv).stdout.trim(), 'installed CLI')
  const manifest = path.join(project, 'package.json')
  const pkg = JSON.parse(fs.readFileSync(manifest, 'utf8'))
  fs.writeFileSync(path.join(project, 'installed-script.cjs'), 'console.log("installed npm script")')
  pkg.scripts = { 'cli-check': 'dotenvx installed-script.cjs' }
  fs.writeFileSync(manifest, JSON.stringify(pkg))
  assert.equal(run(npm, ['run', '--silent', 'cli-check'], project, installedEnv).stdout.trim(), 'installed npm script')

  fs.writeFileSync(path.join(project, 'app.cjs'), "const {config,getSync}=require('@dotenvx/dotenvx'); config(); console.log(getSync('HELLO'));\n")
  fs.writeFileSync(path.join(project, 'app.mjs'), "import sdk,{config,get} from '@dotenvx/dotenvx'; config(); console.log(await get('HELLO')); if(sdk.config!==config)throw new Error('default export');\n")
  for (const file of ['app.cjs', 'app.mjs']) {
    const result = run(process.execPath, [file], project, env)
    assert.equal(result.stdout, 'World\n')
    assert.equal(result.stderr, '')
  }
  fs.writeFileSync(path.join(project, 'preload.cjs'), 'console.log(process.env.HELLO)\n')
  fs.writeFileSync(path.join(project, 'read.mjs'), 'export const hello = process.env.HELLO\n')
  fs.writeFileSync(path.join(project, 'preload.mjs'), "import {hello} from './read.mjs'; console.log(hello)\n")
  const modes = [
    ['--require', '@dotenvx/dotenvx/config', 'preload.cjs'],
    ['--require', '@dotenvx/dotenvx/config.js', 'preload.cjs'],
    ['--import', '@dotenvx/dotenvx/config', 'preload.mjs'],
    ['--import', '@dotenvx/dotenvx/config.js', 'preload.mjs']
  ]
  for (const args of modes) assert.equal(run(process.execPath, args, project, { ...env, DOTENV_CONFIG_PATH: 'custom.env' }).stdout, 'Custom\n')
  fs.writeFileSync(path.join(project, 'side-effect.mjs'), "import '@dotenvx/dotenvx/config'; console.log(process.env.HELLO)\n")
  assert.equal(run(process.execPath, ['side-effect.mjs'], project, env).stdout, 'World\n')

  fs.writeFileSync(path.join(project, 'app.mts'), `
    import dotenvx, {config,parse,get,getSync, type ConfigOptions} from '@dotenvx/dotenvx';
    const options: ConfigOptions = {processEnv:{},path:new URL('file:///tmp/.env'),strict:true};
    const value: string | undefined = config(options).parsed.HELLO;
    const parsed: Record<string,string> = parse(Buffer.from('HELLO=World'));
    const asyncValue: string | undefined = await get('HELLO',options);
    const values: Record<string,string> = await get();
    const formatted: string = getSync(undefined,{format:'eval-export'});
    dotenvx.config();
    // @ts-expect-error unknown output format
    getSync(undefined,{format:'invalid'});
    // @ts-expect-error source must be text or Buffer
    parse(123);
  `)
  fs.writeFileSync(path.join(project, 'app.cts'), "import dotenvx = require('@dotenvx/dotenvx'); const result: string|undefined=dotenvx.getSync('HELLO');\n")
  fs.writeFileSync(path.join(project, 'tsconfig.json'), JSON.stringify({
    compilerOptions: { strict: true, noEmit: true, module: 'NodeNext', moduleResolution: 'NodeNext', target: 'ES2022', typeRoots: [path.join(packageRoot, 'node_modules/@types')] },
    include: ['app.mts', 'app.cts']
  }))
  run(process.execPath, [path.join(packageRoot, 'node_modules/typescript/bin/tsc'), '--project', 'tsconfig.json'], project, env)
})
