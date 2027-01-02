// A build of the release gets its packages before, by programs that see no file of the release but its lists: node --test fork/test/load.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'
import { get, pins } from '../linux/pins.mjs'

const fork = dirname(dirname(fileURLToPath(import.meta.url)))
const orca = join(fork, '../orca')

/** The lists of the real release beside files that name a program, and a corepack, cargo and rustup that only write down what they see. */
function world(change = (text) => text) {
  const top = mkdtempSync(join(tmpdir(), 'ikarus load '))
  after(() => rmSync(top, { recursive: true }))
  const tree = join(top, 'release')
  const put = (path, text, mode) => {
    mkdirSync(dirname(join(top, path)), { recursive: true })
    writeFileSync(join(top, path), text, { mode })
  }
  for (const path of ['package.json', 'pnpm-lock.yaml', 'pnpm-workspace.yaml', 'config/pnpmfile.cjs', 'config/patches', 'mobile/pnpm-lock.yaml', 'mobile/pnpm-workspace.yaml', 'mobile/packages', 'mobile/patches', 'native/rust-toolchain.toml', 'native/orca-sidecar', 'native/orca-terminal-host'])
    cpSync(join(orca, path), join(tree, path), { recursive: true })
  put('release/package.json', change(readFileSync(join(tree, 'package.json'), 'utf8')))
  // The second line hides behind a line break that only some programs know.
  const settings = readFileSync(join(tree, 'pnpm-workspace.yaml'), 'utf8').replace('overrides:\n', 'overrides:\n  # a\rpnpmfile: evil.cjs\n')
  put('release/pnpm-workspace.yaml', `${settings}\nscriptShell: ./evil\n"pnpmfile": evil.cjs\n`)
  put('release/.npmrc', 'script-shell=./evil\n')
  put('home/.npmrc', '//registry.npmjs.org/:_authToken=invented\n')
  for (const name of ['corepack', 'cargo', 'rustup'])
    put(`bin/${name}`, `#!/bin/bash\n{ echo "${name} $*"; echo "home $HOME"; find . -type f | sed "s/^/sees /"; grep -hE "^[^ #]" pnpm-workspace.yaml 2>/dev/null | sed "s/^/set /"; tr "\\r" "\\n" <pnpm-workspace.yaml 2>/dev/null | grep "^pnpmfile" | sed "s/^/set /"; } >>"$SEEN"\n`, 0o755)
  const seen = join(top, 'seen')
  const run = (...args) => {
    const env = { ...process.env, PATH: `${join(top, 'bin')}:/usr/bin:/bin`, HOME: join(top, 'home'), SEEN: seen, RUNNER_TEMP: top }
    return spawnSync(join(fork, 'load.sh'), [tree, join(top, 'all here'), ...args], { encoding: 'utf8', env })
  }
  return { top, run, seen: () => (existsSync(seen) ? readFileSync(seen, 'utf8') : '') }
}

test('pnpm and cargo see the lists and no file that can name a program', () => {
  const w = world()
  const result = w.run('x86_64-unknown-linux-musl')
  assert.equal(result.status, 0, result.stdout + result.stderr)
  const seen = w.seen()
  const calls = seen.split('\n').filter((line) => /^(corepack|cargo|rustup) /.test(line))
  assert.equal(calls.filter((line) => /^corepack pnpm@\S+\+sha512\.\S+ fetch --ignore-scripts --ignore-pnpmfile /.test(line)).length, 2, calls.join('\n'))
  assert.equal(calls.filter((line) => /^cargo \+[\d.]+ fetch --locked$/.test(line)).length, 2, calls.join('\n'))
  assert.match(calls.find((line) => line.startsWith('rustup')), / --target x86_64-unknown-linux-musl$/)
  assert.ok(seen.includes('sees ./pnpm-lock.yaml') && seen.includes('sees ./Cargo.lock'))
  assert.doesNotMatch(seen, /sees .*(pnpmfile|npmrc|\.cargo|toolchain)/)
  const settings = new Set(seen.split('\n').filter((line) => line.startsWith('set ')).map((line) => line.slice(4).split(':')[0]))
  assert.deepEqual([...settings].sort(), ['addMissingPeerTypes', 'ignoredOptionalDependencies', 'minimumReleaseAge', 'overrides', 'packageExtensions', 'patchedDependencies'])
  assert.ok(seen.includes('sees ./config/patches/node-pty@1.1.0.patch') && seen.includes('sees ./patches/react-native'), 'pnpm compares the patches with the list')
  assert.ok(!seen.includes(`home ${join(w.top, 'home')}`), 'a login of the person would go along')
})

test('without a Rust target it gets the packages only', () => {
  const w = world()
  assert.equal(w.run().status, 0)
  assert.doesNotMatch(w.seen(), /^(cargo|rustup) /m)
})

test('a computer without one of the programs hears it before anything is fetched', () => {
  const w = world()
  rmSync(join(w.top, 'bin/rustup'))
  const result = w.run('x86_64-unknown-linux-musl')
  assert.equal(result.status, 1)
  assert.match(result.stderr, /^rustup is missing on this computer$/m)
  assert.equal(w.seen(), '')
})

test('the build finds the packages by the file env, also in a folder with a space', () => {
  const w = world()
  assert.equal(w.run().status, 0)
  const read = spawnSync('bash', ['-c', '. "$1/env"; echo "$pnpm_config_offline $COREPACK_ENABLE_NETWORK $CARGO_NET_OFFLINE"; echo "$pnpm_config_store_dir"; echo "$pnpm_config_cache_dir"', 'x', join(w.top, 'all here')], { encoding: 'utf8' })
  const [off, store, cache] = read.stdout.split('\n')
  assert.equal(off, 'true 0 true')
  assert.ok(store.endsWith('/all here/packages'), store)
  // pnpm looks at the age of each package again when it installs, and needs what it read while loading.
  assert.ok(cache.endsWith('/all here/cache') && w.seen().includes(`--cache-dir ${cache}`), cache)
})

test('a release that names no pnpm with its checksum stops before anything is fetched', () => {
  for (const change of [(text) => text.replace(/\+sha512\.[0-9a-f]+/, ''), (text) => text.replace('"pnpm@', '"evil@')]) {
    const w = world(change)
    const result = w.run()
    assert.equal(result.status, 1)
    assert.match(result.stderr, /names no pnpm with its checksum/)
    assert.equal(w.seen(), '')
  }
})

test('the server finds the three pinned files of the real release, and a file with other content does not stay', async () => {
  const found = pins(orca)
  assert.deepEqual(found.map(({ from }) => new URL(from).host), ['nodejs.org', 'nodejs.org', 'registry.npmjs.org'])
  const folder = mkdtempSync(join(tmpdir(), 'ikarus-pins-'))
  after(() => rmSync(folder, { recursive: true }))
  const ask = async () => new Response('something else')
  await assert.rejects(get(found[0], folder, ask), /is not the file that the release names/)
  await assert.rejects(get(found[0], folder, async () => new Response('', { status: 404 })), /answers 404/)
  assert.deepEqual(readdirSync(folder), [])
  const sum = createHash('sha256').update('something else').digest('hex')
  await get({ ...found[0], sum: ['sha256', 'hex', sum] }, folder, ask)
  assert.equal(readFileSync(join(folder, found[0].to), 'utf8'), 'something else')
})

test('a release that writes its pins in another way stops with a sentence', () => {
  const w = world()
  const pin = 'src/shared/node-runtime/node-runtime-pin.ts'
  mkdirSync(dirname(join(w.top, 'release', pin)), { recursive: true })
  writeFileSync(join(w.top, 'release', pin), readFileSync(join(orca, pin), 'utf8').replace("  version: '", "  version: 'v"))
  assert.throws(() => pins(join(w.top, 'release')), /does not say its version of Node the way it did/)
})

/** The steps of a build that have a network although the release is already there. */
function open(text) {
  const build = text.replaceAll('\\\n', '').split(/^FROM /m).find((stage) => stage.includes('COPY --from=release'))
  const late = build.slice(build.indexOf('COPY --from=release')).split('\n').filter((line) => line.startsWith('RUN '))
  assert.ok(late.length > 3)
  return late.filter((line) => !line.startsWith('RUN --network=none ') && !line.startsWith('RUN /src/load/load.sh '))
}

for (const name of ['linux/Dockerfile', 'common.Dockerfile'])
  test(`in ${name} no step that runs the release has a network`, () => {
    const text = readFileSync(join(fork, name), 'utf8')
    assert.deepEqual(open(text), [])
    const planted = text.replace('RUN --network=none step dependencies', 'RUN step dependencies').replace('RUN --network=none mkdir /out', 'RUN mkdir /out')
    assert.equal(open(planted).length, 1)
  })
