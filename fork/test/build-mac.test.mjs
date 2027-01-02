// The build for the Mac has no way out, whatever a program of the release tries: node --test fork/test/build-mac.test.mjs
// It needs a Mac with a network, because the build first looks that its fence makes the difference.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createRequire } from 'node:module'
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'

const fork = dirname(dirname(fileURLToPath(import.meta.url)))
const require = createRequire(import.meta.url)
const onMac = { skip: process.platform !== 'darwin' && 'only a Mac has this fence' }
// Every node and pnpm of the build is this one. It writes down what it was asked and what two calls to outside said.
const spy = `#!${process.execPath}
const { spawnSync } = require('node:child_process'), { appendFileSync } = require('node:fs'), net = require('node:net'), dns = require('node:dns')
const words = process.argv.slice(2)
if (words[0] === '-p') process.exit(spawnSync(process.execPath, words, { stdio: 'inherit' }).status)
const s = net.connect({ host: '1.1.1.1', port: 443 })
const end = (address) => { s.destroy(); dns.lookup('example.com', (e) => { appendFileSync(process.env.SPY, JSON.stringify({ words: words.join(' '), address, name: e ? e.code : 'open' }) + '\\n'); process.exit(0) }) }
s.setTimeout(5000, () => end('no answer')); s.on('connect', () => end('open')); s.on('error', (e) => end(e.code))
`
function build(change = (text) => text) {
  const root = mkdtempSync(join(tmpdir(), 'ikarus-build-'))
  after(() => rmSync(root, { recursive: true }))
  const put = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true })
    writeFileSync(join(root, path), text)
  }
  cpSync(join(fork, 'mac'), join(root, 'fork/mac'), { recursive: true })
  cpSync(join(fork, 'steps.sh'), join(root, 'fork/steps.sh'))
  const script = readFileSync(join(fork, 'mac/build.sh'), 'utf8')
  put('fork/mac/build.sh', change(script))
  for (const name of ['node', 'pnpm']) {
    put(`bin/${name}`, spy)
    chmodSync(join(root, 'bin', name), 0o755)
  }
  put('tree/.github/scripts/install-desktop-dependencies.sh', 'pnpm install\n')
  for (const path of ['tree/src/shared/ikarus/source.json', 'tree/dist/mac-arm64/Ikarus.app/Contents/Resources/ikarus-source.json']) put(path, '{}\n')
  put('load/env', 'export FROM_LOAD=yes\n')
  put('load/electron/x/electron-v1-darwin-arm64.zip', '')
  rmSync(join(root, 'load/electron/x/electron-v1-darwin-arm64.zip'))
  for (const name of ['default_app.asar', 'kept']) put(`zip/Electron.app/Contents/Resources/${name}`, 'x')
  spawnSync('zip', ['-qr', join(root, 'load/electron/x/electron-v1-darwin-arm64.zip'), 'Electron.app'], { cwd: join(root, 'zip') })
  put('headers/node_headers/include/node/common.gypi', 'electron')
  spawnSync('tar', ['-czf', join(root, 'load/headers.tar.gz'), '-C', join(root, 'headers'), 'node_headers'])
  const { IKARUS_SHUT, RUNNER_TEMP, ...env } = process.env
  const result = spawnSync(join(root, 'fork/mac/build.sh'), ['tree', 'common', 'files', 'list', 'box/app', 'load'], { cwd: root, encoding: 'utf8', env: { ...env, PATH: `${join(root, 'bin')}:${process.env.PATH}`, SPY: join(root, 'spy'), GITHUB_OUTPUT: join(root, 'output') } })
  const calls = existsSync(join(root, 'spy')) ? readFileSync(join(root, 'spy'), 'utf8').trim().split('\n').map((line) => JSON.parse(line)) : []
  return { root, calls, ...result }
}

test('no program that the build starts reaches anything outside', onMac, () => {
  const { root, calls, status, stdout, stderr } = build()
  assert.equal(status, 0, stdout + stderr)
  for (const part of ['handover.mjs take', 'install', 'names.mjs', 'pictures.mjs', 'build:native', 'terminal-host', 'sidecar', 'ensure:electron-runtime', 'electron-builder', 'handover.mjs give']) assert.ok(calls.some(({ words }) => words.includes(part)), `${part} did not run`)
  for (const { words, address, name } of calls) assert.deepEqual({ words, address, name }, { words, address: 'EPERM', name: 'ENOTFOUND' })
  // After a fault a person reads these, so they do not go with the temporary folder of the fence.
  assert.ok(readdirSync(join(root, 'load')).some((name) => name.startsWith('build-logs.') && existsSync(join(root, 'load', name, 'dependencies.log'))))
  // What the packer gets is the loaded Electron without the app that stands in it as an example.
  assert.match(calls.find(({ words }) => words.includes('electron-builder')).words, /-c\.electronDist=\S*\/load\/electron\.zip/)
  const inside = spawnSync('unzip', ['-Z1', join(root, 'load/electron.zip')], { encoding: 'utf8' }).stdout
  assert.ok(inside.includes('Resources/kept') && !inside.includes('default_app.asar'), inside)
})
test('a build that somebody takes out of the fence stops before the first program', onMac, () => {
  const { calls, status, stdout } = build((text) => {
    const open = text.replace(/^\[ "\$\{IKARUS_SHUT.*\n/m, '')
    assert.notEqual(open, text)
    return open
  })
  assert.deepEqual({ status, calls }, { status: 3, calls: [] }, stdout)
})
test('the word of the fence alone opens nothing, also on a Mac without a network', onMac, () => {
  const { calls, status, stderr } = build((text) => {
    const open = text.replace(/^\[ "\$\{IKARUS_SHUT.*\n/m, '').replace('/usr/bin/curl', '/usr/bin/false')
    assert.ok(open.includes('/usr/bin/false'))
    return open
  })
  assert.deepEqual({ status, calls }, { status: 3, calls: [] }, stderr)
})
test('no program in the fence has the Mac start a service, and no word opens the fence', onMac, () => {
  // No such service is there, so nothing starts here. What differs is whether the Mac is asked at all.
  const ask = ['/bin/launchctl', 'kickstart', `gui/${process.getuid()}/ikarus.not.there`]
  const run = (...words) => spawnSync(words[0], words.slice(1), { encoding: 'utf8' })
  assert.match(run(...ask).stderr, /Could not find/)
  const shut = join(fork, 'mac/shut.sh')
  const closed = run(shut, ...ask)
  assert.ok(closed.status !== 0 && !closed.stderr.includes('Could not find'), closed.stderr)
  assert.equal(run(shut, '/bin/echo', 'hi').stdout, 'hi\n')
  assert.notEqual(run(shut, '-D', 'own=/', '/usr/bin/true').status, 0)
  assert.equal(run(shut).status, 2)
})
test('the Swift of the Mac builds inside the fence', onMac, () => {
  const folder = mkdtempSync(join(tmpdir(), 'ikarus-swift-'))
  after(() => rmSync(folder, { recursive: true }))
  mkdirSync(join(folder, 'Sources/tiny'), { recursive: true })
  writeFileSync(join(folder, 'Package.swift'), '// swift-tools-version:5.9\nimport PackageDescription\nlet package = Package(name: "tiny", targets: [.executableTarget(name: "tiny")])\n')
  writeFileSync(join(folder, 'Sources/tiny/main.swift'), 'print("hi")\n')
  const swift = (program) => spawnSync('/usr/bin/sandbox-exec', ['-D', `own=${folder}`, '-f', join(fork, 'mac/shut.sb'), program, 'build', '--package-path', folder], { encoding: 'utf8' })
  const plain = swift('/usr/bin/swift')
  assert.ok(plain.status !== 0 && (plain.stdout + plain.stderr).includes('sandbox_apply'), 'Swift does without our own file fork/mac/tools/swift now')
  const ours = swift(join(fork, 'mac/tools/swift'))
  assert.equal(ours.status, 0, ours.stdout + ours.stderr)
})
test('the packer starts no whole app for a cache on a Mac, and elsewhere it still does', async () => {
  const seam = JSON.parse(readFileSync(join(fork, 'seam/mac/code-cache.json'), 'utf8'))
  // The temporary folder of a Mac lies behind a link, and Node remembers a file under its real path.
  const folder = realpathSync(mkdtempSync(join(tmpdir(), 'ikarus-cache-')))
  after(() => rmSync(folder, { recursive: true }))
  const resources = join(folder, 'app.app/Contents/Resources')
  const old = join(resources, 'node-compile-cache/old')
  const cache = (text) => {
    writeFileSync(join(folder, 'cache.cjs'), text)
    delete require.cache[join(folder, 'cache.cjs')]
    mkdirSync(old, { recursive: true })
    // No app lies there, so looking for it is as far as this can come.
    return require(join(folder, 'cache.cjs')).generateNodeCompileCache({ appOutDir: folder, resourcesDir: resources, platform: process.platform, arch: process.arch, productFilename: 'app', executableName: 'app' })
  }
  const release = readFileSync(join(fork, '../orca', seam.file), 'utf8')
  assert.equal(release.split(seam.line).length, 2)
  await assert.rejects(cache(release), /missing packaged executable/)
  const changed = cache(release.replace(seam.line, seam.text))
  if (process.platform !== 'darwin') return assert.rejects(changed, /missing packaged executable/)
  assert.deepEqual(await changed, { skipped: true })
  assert.ok(!existsSync(old))
})
test('GitHub starts each half of the build only through the script that closes it', () => {
  const flow = readFileSync(join(dirname(fork), '.github/workflows/fork-mac.yml'), 'utf8')
  const lines = flow.split('\n').map((line) => line.trim()).filter((line) => !line.startsWith('#'))
  assert.deepEqual(lines.filter((line) => line.includes('fork/common.sh')), [])
  assert.equal(lines.filter((line) => line.includes('fork/closed.sh "$RUNNER_TEMP/orca" box/common')).length, 1)
  assert.ok(lines.some((line) => line.includes('fork/mac/build.sh')))
  assert.ok(!lines.some((line) => line.includes('IKARUS_SHUT')), 'the workflow tells build.sh that it is closed already')
})
