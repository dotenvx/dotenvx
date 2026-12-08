const assert = require('node:assert/strict')
const { spawnSync } = require('node:child_process')
const { copyFileSync, mkdtempSync, rmSync, writeFileSync } = require('node:fs')
const { tmpdir } = require('node:os')
const { join } = require('node:path')
const { test } = require('node:test')

// Test-only keypair and ciphertext shared with the Ruby and Python suites.
const privateKey = 'a4547dcd9d3429615a3649bb79e87edb62ee6a74b007075e9141ae44f5fb412c'
const publicKey = '03da6adce70a0e5b1b518357e8b5ecc9d85e79284908b4a87ed0c9974bcae60fa4'
const encryptedWorld = 'encrypted:BE9Y7LKANx77X1pv1HnEoil93fPa5c9rpL/1ps48uaRT9zM8VR6mHx9yM+HktKdsPGIZELuZ7rr2mn1gScsmWitppAgE/1lVprNYBCqiYeaTcKXjDUXU5LfsEsflnAsDhT/kWG1l'

function setup (t) {
  const dir = mkdtempSync(join(tmpdir(), 'next-env-'))
  const originalEnv = { ...process.env }
  delete process.env.NODE_ENV
  process.env.PATH = dir
  const entry = require.resolve(process.env.NEXT_ENV_TEST_ENTRY || '..')
  t.after(() => {
    for (const key of Object.keys(process.env)) {
      if (!Object.hasOwn(originalEnv, key)) delete process.env[key]
    }
    Object.assign(process.env, originalEnv)
    delete require.cache[entry]
    rmSync(dir, { recursive: true, force: true })
  })

  for (const key of ['HELLO', 'DOTENV_PUBLIC_KEY', 'DOTENV_PRIVATE_KEY', '__NEXT_PROCESSED_ENV', 'DOTENV_OVERLOAD']) {
    delete process.env[key]
  }

  return { dir, loadEnvConfig: require(entry).loadEnvConfig }
}

test('loads HELLO from .env', t => {
  const { dir, loadEnvConfig } = setup(t)
  writeFileSync(join(dir, '.env'), 'HELLO=World\n')

  const { combinedEnv, parsedEnv, loadedEnvFiles } = loadEnvConfig(dir)

  assert.equal(process.env.HELLO, 'World')
  assert.equal(combinedEnv.HELLO, 'World')
  assert.deepEqual(parsedEnv, { HELLO: 'World' })
  assert.equal(loadedEnvFiles[0].path, '.env')
  assert.deepEqual(loadedEnvFiles[0].env, { HELLO: 'World' })
})

test('decrypts HELLO from .env using .env.keys', t => {
  const { dir, loadEnvConfig } = setup(t)
  writeFileSync(join(dir, '.env'), `DOTENV_PUBLIC_KEY=${publicKey}\nHELLO=${encryptedWorld}\n`)
  writeFileSync(join(dir, '.env.keys'), `DOTENV_PRIVATE_KEY=${privateKey}\n`)

  const { parsedEnv, loadedEnvFiles } = loadEnvConfig(dir)

  assert.equal(process.env.HELLO, 'World')
  assert.equal(parsedEnv.HELLO, 'World')
  assert.equal(loadedEnvFiles[0].env.HELLO, 'World')
  assert.equal(process.env.DOTENV_PRIVATE_KEY, undefined)
})

test('keeps Next.js file order and inherited environment precedence', t => {
  const { dir, loadEnvConfig } = setup(t)
  process.env.NEXT_ENV_TEST_EXISTING = 'inherited'
  writeFileSync(join(dir, '.env.production.local'), 'HELLO=local\n')
  writeFileSync(join(dir, '.env'), 'HELLO=base\nNEXT_ENV_TEST_EXISTING=file\n')

  const { parsedEnv, loadedEnvFiles } = loadEnvConfig(dir)

  assert.deepEqual(parsedEnv, { HELLO: 'local' })
  assert.equal(process.env.NEXT_ENV_TEST_EXISTING, 'inherited')
  assert.deepEqual(loadedEnvFiles.map(file => file.path), ['.env.production.local', '.env'])
})

test('throws on a strict Dotenv.toml error before injecting values', t => {
  const { dir, loadEnvConfig } = setup(t)
  delete process.env.NEXT_ENV_TEST_REQUIRED
  writeFileSync(join(dir, '.env'), 'HELLO=World\n')
  writeFileSync(join(dir, 'Dotenv.toml'), 'strict = true\nenv."NEXT_ENV_TEST_REQUIRED" = { required = true }\n')

  const log = { error () {} }
  assert.throws(() => loadEnvConfig(dir, false, log), /NEXT_ENV_TEST_REQUIRED/)
  assert.equal(process.env.HELLO, undefined)
})

