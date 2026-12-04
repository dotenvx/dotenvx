const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const { test } = require('node:test')
const sdk = require('..')

const invoke = {
  config: options => sdk.config(options),
  parse: options => sdk.parse('HELLO=World', options),
  getSync: options => sdk.getSync(undefined, options),
  get: options => sdk.get(undefined, options)
}

function rejects (method, options, check) {
  assert.throws(() => invoke[method](options), check)
}

test('every SDK method rejects unsupported options, including disabled and undefined legacy flags', () => {
  for (const method of Object.keys(invoke)) {
    for (const [name, value] of [['debug', false], ['verbose', undefined], ['noSpinner', true], ['DOTENV_KEY', 'fixture-secret-do-not-echo'], ['typo', 'fixture-secret-do-not-echo']]) {
      rejects(method, { [name]: value }, error => {
        assert.ok(error instanceof TypeError)
        assert.equal(error.message, `Unsupported dotenvx ${method === 'getSync' ? 'get' : method} option: ${name}`)
        assert.doesNotMatch(error.message, /fixture-secret-do-not-echo/)
        return true
      })
    }
  }
})

test('options are scoped to their methods instead of accepting ignored loader or getter fields', () => {
  for (const method of ['config', 'get', 'getSync']) {
    rejects(method, { privateKey: 'fixture-secret' }, /Unsupported.*option: privateKey/)
  }
  for (const name of ['path', 'cwd', 'envs', 'encoding', 'quiet', 'token', 'all', 'format', 'resolveReferences']) {
    rejects('parse', { [name]: undefined }, /Unsupported dotenvx parse option/)
  }
  for (const name of ['all', 'format']) {
    rejects('config', { [name]: undefined }, /Unsupported dotenvx config option/)
  }
})

test('privateKeyName and unknown nested env source fields are rejected', () => {
  for (const method of ['config', 'get', 'getSync']) {
    for (const type of ['env', 'envFile']) {
      rejects(method, { envs: [{ type, value: '.env', privateKeyName: 'DOTENV_PRIVATE_KEY' }] }, /Unsupported.*envs\[0\] option: privateKeyName/)
    }
    rejects(method, { envs: [null] }, /envs\[0\].*options object/)
    rejects(method, { envs: [{ type: 'env', value: 'HELLO=World', typo: true }] }, /Unsupported.*envs\[0\] option: typo/)
  }
})

test('invalid option values fail with useful errors that do not echo their values', () => {
  const bad = [
    ['overload', 'true'], ['strict', 1], ['processEnv', null], ['ignore', [42]],
    ['logLevel', 'fixture-secret-do-not-echo'], ['logLevel', 'debug']
  ]
  for (const method of Object.keys(invoke)) {
    for (const [name, value] of bad) {
      rejects(method, { [name]: value }, error => {
        assert.ok(error instanceof TypeError)
        assert.match(error.message, new RegExp(name))
        assert.doesNotMatch(error.message, /fixture-secret-do-not-echo/)
        return true
      })
    }
  }
  rejects('parse', { privateKey: 123 }, /privateKey must be a string/)
  rejects('config', { token: 123 }, /token must be a string/)
  rejects('config', { encoding: '' }, /UTF-8/)
  rejects('get', { all: 'true' }, /all must be a boolean/)
  rejects('getSync', { format: '' }, /format must be one of/)
})

test('validation precedes file loading, command substitutions, and environment injection', t => {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), 'dotenvx-options-'))
  t.after(() => fs.rmSync(cwd, { recursive: true, force: true }))
  const marker = path.join(cwd, 'should-not-exist')
  const quoted = `'${marker.replaceAll("'", "'\\''")}'`
  fs.writeFileSync(path.join(cwd, '.env'), `VALUE="$(printf touched > ${quoted})"\nOTHER=loaded\n`)
  const target = { EXISTING: 'unchanged' }
  assert.throws(() => sdk.config({ cwd, processEnv: target, debug: true }), /Unsupported/)
  assert.throws(() => sdk.getSync(undefined, { cwd, processEnv: target, format: 'unknown' }), /format/)
  assert.throws(() => sdk.get(undefined, { cwd, processEnv: target, format: 'unknown' }), /format/)
  assert.throws(() => sdk.parse(`VALUE="$(printf touched > ${quoted})"`, { processEnv: target, path: '.env' }), /Unsupported/)
  assert.equal(fs.existsSync(marker), false)
  assert.deepEqual(target, { EXISTING: 'unchanged' })
})

test('non-object options and hidden unsupported keys are rejected without reading their values', () => {
  for (const method of Object.keys(invoke)) {
    for (const value of [null, [], 'options', new Date(), Object.create({ debug: true })]) {
      rejects(method, value, /options object/)
    }
    const hidden = Object.defineProperty({}, 'debug', { get () { throw new Error('must not evaluate unknown options') } })
    rejects(method, hidden, /Unsupported.*option: debug/)
    rejects(method, { [Symbol('custom')]: true }, /Unsupported.*Symbol\(custom\)/)
  }
  assert.deepEqual(sdk.parse('HELLO=World', Object.assign(Object.create(null), { processEnv: {}, overload: false })), { HELLO: 'World' })
})

test('TypeScript no longer exposes privateKeyName and rejects unsupported method options', t => {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), 'dotenvx-option-types-'))
  t.after(() => fs.rmSync(cwd, { recursive: true, force: true }))
  const root = path.resolve(__dirname, '..')
  const modulePath = root.replaceAll('\\', '/')
  fs.writeFileSync(path.join(cwd, 'options.ts'), `
    import {config,parse,get,getSync,type EnvSource} from ${JSON.stringify(modulePath)};
    const source: EnvSource = {type:'env',value:'HELLO=World'};
    config({envs:[source],encoding:'utf8'});
    parse('HELLO=World',{privateKey:'key',processEnv:{}});
    get(undefined,{all:true,format:'eval'});
    getSync('HELLO',{strict:true});
    const immediate: string | undefined = get('HELLO');
    const values: Record<string,string> = get();
    const formatted: string = get(undefined,{format:'eval-export'});
    const alias: typeof get = getSync;
    // @ts-expect-error get returns a value, not a Promise
    const promised: Promise<string|undefined> = get('HELLO');
    // @ts-expect-error privateKeyName was removed
    const removed: EnvSource = {type:'env',value:'HELLO=World',privateKeyName:'DOTENV_PRIVATE_KEY'};
    // @ts-expect-error debug is not a supported SDK option
    config({debug:true});
    // @ts-expect-error parse does not load files
    parse('HELLO=World',{path:'.env'});
    // @ts-expect-error privateKey belongs only to parse
    get('HELLO',{privateKey:'key'});
  `)
  const result = spawnSync(process.execPath, [path.join(root, 'node_modules/typescript/bin/tsc'), '--strict', '--noEmit', '--target', 'ES2022', '--module', 'Node16', '--typeRoots', path.join(root, 'node_modules/@types'), path.join(cwd, 'options.ts')], { encoding: 'utf8', timeout: 30000 })
  assert.ifError(result.error)
  assert.equal(result.status, 0, result.stdout + result.stderr)
})
