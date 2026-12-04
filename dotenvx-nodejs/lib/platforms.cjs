// Keep published names compatible with the existing standalone binary packages.
const platforms = {
  'darwin-arm64': { name: '@dotenvx/dotenvx-darwin-arm64', os: 'darwin', cpu: 'arm64', target: 'aarch64-apple-darwin', runner: 'macos-15' },
  'darwin-x64': { name: '@dotenvx/dotenvx-darwin-x86_64', os: 'darwin', cpu: 'x64', target: 'x86_64-apple-darwin', runner: 'macos-15-intel' },
  'linux-x64-gnu': { name: '@dotenvx/dotenvx-linux-x86_64', os: 'linux', cpu: 'x64', libc: 'glibc', target: 'x86_64-unknown-linux-gnu', runner: 'ubuntu-24.04', container: 'quay.io/pypa/manylinux_2_28_x86_64' },
  'linux-arm64-gnu': { name: '@dotenvx/dotenvx-linux-arm64', os: 'linux', cpu: 'arm64', libc: 'glibc', target: 'aarch64-unknown-linux-gnu', runner: 'ubuntu-24.04-arm', container: 'quay.io/pypa/manylinux_2_28_aarch64' },
  'linux-x64-musl': { name: '@dotenvx/dotenvx-linux-x86_64-musl', os: 'linux', cpu: 'x64', libc: 'musl', target: 'x86_64-unknown-linux-musl', runner: 'ubuntu-24.04', container: 'node:24-alpine' },
  'linux-arm64-musl': { name: '@dotenvx/dotenvx-linux-arm64-musl', os: 'linux', cpu: 'arm64', libc: 'musl', target: 'aarch64-unknown-linux-musl', runner: 'ubuntu-24.04-arm', container: 'node:24-alpine' },
  'win32-x64': { name: '@dotenvx/dotenvx-windows-x86_64', os: 'win32', cpu: 'x64', target: 'x86_64-pc-windows-msvc', runner: 'windows-2022' },
  'win32-arm64': { name: '@dotenvx/dotenvx-windows-arm64', os: 'win32', cpu: 'arm64', target: 'aarch64-pc-windows-msvc', runner: 'windows-11-arm' }
}

function currentPlatform (platform = process.platform, arch = process.arch, libc) {
  const base = `${platform}-${arch}`
  if (libc !== undefined) return base + libc
  if (platform !== 'linux') return base
  return base + (process.report.getReport().header.glibcVersionRuntime ? '-gnu' : '-musl')
}

module.exports = { platforms, currentPlatform }
