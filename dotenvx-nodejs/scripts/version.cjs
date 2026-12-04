// npm version updates package.json before running this lifecycle hook.
const fs = require('node:fs')
const path = require('node:path')
const { platforms } = require('../lib/platforms.cjs')
const root = path.resolve(__dirname, '..')
const manifestPath = path.join(root, 'package.json')
const pkg = JSON.parse(fs.readFileSync(manifestPath, 'utf8'))
pkg.optionalDependencies = Object.fromEntries(Object.values(platforms).map(entry => [entry.name, pkg.version]))
fs.writeFileSync(manifestPath, JSON.stringify(pkg, null, 2) + '\n')
const lockPath = path.join(root, 'package-lock.json')
const lock = JSON.parse(fs.readFileSync(lockPath, 'utf8'))
lock.version = pkg.version
lock.packages[''].version = pkg.version
lock.packages[''].optionalDependencies = pkg.optionalDependencies
for (const entry of Object.values(platforms)) {
  lock.packages[`node_modules/${entry.name}`] = {
    version: pkg.version,
    resolved: `https://registry.npmjs.org/${entry.name}/-/${entry.name.split('/')[1]}-${pkg.version}.tgz`,
    optional: true, os: [entry.os], cpu: [entry.cpu],
    ...(entry.libc ? { libc: [entry.libc] } : {}),
    license: pkg.license, engines: pkg.engines
  }
}
fs.writeFileSync(lockPath, JSON.stringify(lock, null, 2) + '\n')
