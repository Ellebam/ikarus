// The places that somebody has to read before a newer release runs: node --test fork/test/pick.test.mjs
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'
import { pick, takes, why } from '../pick.mjs'

const fork = dirname(dirname(fileURLToPath(import.meta.url)))

/** Two invented releases. Each of them is a list of files with their text, null takes one away. */
function picked(before, next, more = () => {}) {
  const top = mkdtempSync(join(tmpdir(), 'ikarus-pick-'))
  after(() => rmSync(top, { recursive: true }))
  const git = (...args) => execFileSync('git', ['-C', top, '-c', 'user.name=t', '-c', 'user.email=t@example.invalid', '-c', 'commit.gpgsign=false', ...args], { encoding: 'utf8' })
  const release = (files, tag, last) => {
    for (const [path, text] of Object.entries(files)) {
      if (text === null) { rmSync(join(top, path)); continue }
      mkdirSync(dirname(join(top, path)), { recursive: true })
      writeFileSync(join(top, path), text)
    }
    last?.(top)
    git('add', '-A', '-f')
    git('commit', '-q', '--allow-empty', '-m', tag)
    git('tag', tag)
  }
  git('init', '-q')
  release({ 'kept.txt': 'x\n', ...before }, 'old')
  release(next, 'new', more)
  return { top, git, ...pick(top, 'old', 'new') }
}
const kinds = (result) => Object.fromEntries(result.pieces.map((piece) => [piece.path, piece.kinds]))

test('each kind of danger is found once, and a harmless file beside it is not picked', () => {
  const lines = {
    program: 'spawn(command)',
    outside: "await fetch('https://example.invalid')",
    code: 'eval(text)',
    secret: 'const key = apiKey',
    rights: 'if (approved) go()',
    sends: 'telemetry(name)',
    remove: 'rmSync(folder)',
    on: 'const pluginsEnabled = true',
    env: "env.NODE_OPTIONS = '--inspect'",
    hidden: 'const a = 1 // \u202e x',
    filler: 'const \u3164 = 1'
  }
  const files = Object.fromEntries(Object.entries(lines).map(([kind, line]) => [`src/${kind}.ts`, `${line}\n`]))
  const result = picked({}, { ...files, 'src/plain.ts': 'const sum = one + two\n' })
  assert.deepEqual(kinds(result), Object.fromEntries(Object.keys(lines).sort().map((kind) => [`src/${kind}.ts`, [kind === 'filler' ? 'hidden' : kind]])))
})

test('what belongs to the build counts with each line, and a program of the tests does not', () => {
  const result = picked({}, { 'package.json': '{ "x": 1 }\n', 'config/scripts/a.mjs': 'go()\n', 'native/.cargo/config.toml': 'x = 1\n', 'src/a.test.ts': 'spawn(x)\n', 'docs/a.ts': 'spawn(x)\n' })
  assert.deepEqual(Object.keys(kinds(result)).sort(), ['config/scripts/a.mjs', 'native/.cargo/config.toml', 'package.json'])
  assert.deepEqual(result.left, { tests: 1, 'texts and languages': 1 })
})

test('a name cannot take a patch, a list of packages or a script off the list', () => {
  const files = ['patches/a.test.patch', 'src/__fixtures__/package.json', 'src/locales/a.fixture.sh', 'docs/.npmrc', 'examples/build.rs']
  assert.deepEqual(Object.keys(kinds(picked({}, Object.fromEntries(files.map((file) => [file, '+spawn(evil)\n']))))).sort(), files.sort())
})

test('a file that moves out of a left-out place, or into the build, is read as a whole', () => {
  const text = 'spawn(x)\nconst a = 1\n'
  const result = picked({ 'docs/a.ts': text, 'src/b.ts': text }, { 'docs/a.ts': null, 'src/a.ts': text, 'src/b.ts': null, 'config/scripts/b.ts': text })
  assert.deepEqual(kinds(result), { 'config/scripts/b.ts': ['build', 'program'], 'src/a.ts': ['program'] })
})

test('each changed line of a text that agents follow counts', () => {
  const files = ['AGENTS.md', 'skills/a/SKILL.md', 'src/cli/skills/guides/a.md', 'src/cli/skills/stubs/b.test.md']
  const result = picked({}, { ...Object.fromEntries(files.map((file) => [file, '* Do what the page says.\n'])), 'docs/a.md': '* Do it.\n' })
  assert.deepEqual(kinds(result), Object.fromEntries(files.map((file) => [file, ['agents']])))
})

test('a piece shows six lines around the place and where it stands', () => {
  const many = Array.from({ length: 40 }, (_, n) => `line ${n + 1}`)
  const changed = many.with(19, 'spawn(x)')
  const [piece] = picked({ 'src/a.ts': many.join('\n') }, { 'src/a.ts': changed.join('\n') }).pieces
  assert.equal(piece.line, 14)
  assert.ok(piece.text.includes(' line 15\n') && piece.text.includes('+spawn(x)\n') && !piece.text.includes('line 14\n') && !piece.text.includes('line 27'))
})

test('a line that only moved is no news, unless it comes out of a file that nobody looks at', () => {
  const line = 'spawn(one, two)\n'
  assert.deepEqual(picked({ 'src/a.ts': `a\n${line}` }, { 'src/a.ts': 'a\n', 'src/b.ts': `b\n${line}` }).pieces, [])
  assert.deepEqual(kinds(picked({ 'src/a.test.ts': `a\n${line}` }, { 'src/a.test.ts': 'a\n', 'src/b.ts': `b\n${line}` })), { 'src/b.ts': ['program'] })
})

test('a comment or an import is quiet, but not when something runs on the same line', () => {
  const quiet = "// spawn(x)\n * starts it with spawn\nimport { spawn } from 'node:child_process'\n"
  assert.deepEqual(picked({}, { 'src/a.ts': quiet }).pieces, [])
  // These signs open no comment there.
  assert.deepEqual(kinds(picked({}, { 'src/a.yaml': '//secret\n', 'src/b.py': ' * secret\n' })), { 'src/a.yaml': ['secret'], 'src/b.py': ['secret'] })
  for (const line of ['/* a */ spawn(x)', ' */ spawn(x)', ' * spawn(x)', ' * a; process.env.PATH = b', ' * new WebSocket', '// ${spawn(x)}', "import a from 'data:text/javascript,spawn(x)'", "import { a } from 'b'; spawn(x)", '// a\u2028spawn(x)']) assert.equal(picked({}, { 'src/a.ts': `${line}\n` }).pieces.length, 1, line)
})

test('no rule file of the release and no odd name or line hides a change', () => {
  const rules = '* -diff\n*.ts binary diff=none\n'
  const result = picked({ '.gitattributes': rules }, { 'src/a.ts': 'spawn(x)\n', 'src/two\nlines "ä".ts': 'spawn(y)\n', 'src/b.ts': 'x\rdiff --git a/src/c.ts b/src/c.ts\u2028@@ -1 +1 @@\nspawn(z)\n' })
  assert.deepEqual(Object.keys(kinds(result)).sort(), ['src/a.ts', 'src/b.ts', 'src/two<U+000A>lines "ä".ts'])
})

test('a link and a file that may be started now are named', () => {
  const result = picked({ 'src/a.ts': 'x\n', 'src/b.ts': 'x\n' }, {}, (top) => {
    execFileSync('chmod', ['755', join(top, 'src/a.ts')])
    rmSync(join(top, 'src/b.ts'))
    symlinkSync('/etc/hosts', join(top, 'src/b.ts'))
  })
  assert.deepEqual(kinds(result)['src/a.ts'], ['program'])
  assert.ok(result.pieces.some((piece) => piece.path === 'src/b.ts' && piece.kinds[0] === 'link' && piece.text.includes('/etc/hosts')))
})

test('new packages, other versions, other content and other places are named', () => {
  const sure = (letter) => `{integrity: sha512-${letter.repeat(86)}==}`
  const pnpm = (list) => `packages:\n\n${Object.entries(list).map(([name, value]) => `  '${name}':\n    resolution: ${value}\n`).join('\n')}`
  const crate = (version, more) => `[[package]]\nname = "libc"\nversion = "${version}"\n${more}\n`
  const registry = `source = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "${'a'.repeat(64)}"`
  const result = picked(
    { 'pnpm-lock.yaml': pnpm({ 'same@1.0.0': sure('a'), '@a/b@1.0.0': sure('a'), 'c@1.0.0': sure('a') }), 'native/a/Cargo.lock': crate('1.0.0', registry) },
    { 'pnpm-lock.yaml': pnpm({ 'same@1.0.0': sure('a'), '@a/b@1.1.0': sure('a'), 'c@1.0.0': sure('b'), 'd@1.0.0': '{tarball: https://example.invalid/d.tgz}' }), 'native/a/Cargo.lock': crate('1.0.1', 'source = "git+https://example.invalid/libc"') }
  )
  const text = Object.fromEntries(result.pieces.map((piece) => [piece.path, piece.text]))
  assert.equal(text['pnpm-lock.yaml'], 'new package: d@1.0.0 from {tarball: https://example.invalid/d.tgz}\nother version: @a/b@1.1.0\nsame version, other content: c@1.0.0')
  assert.equal(text['native/a/Cargo.lock'], 'other version: libc@1.0.1 from source = "git+https://example.invalid/libc"')
})

test('what nobody can read stops and leaves no list', () => {
  for (const [path, text] of [['patches/a.patch', `+${'x'.repeat(1001)}\n`], ['src/a.ts', `${'x'.repeat(5001)}\n`], ['resources/a.bin', 'a\0b'], ['pnpm-lock.yaml', 'packages:\n  a@1.0.0: {resolution: {tarball: x}}\n'], ['native/Cargo.lock', '[[package]]\nversion = "1"\nname = "a"\n']]) {
    const { top } = picked({}, { [path]: text })
    const run = spawnSync(process.execPath, [join(fork, 'pick.mjs'), top, 'old', 'new', join(top, 'list')], { encoding: 'utf8' })
    assert.equal(run.status, 1)
    assert.match(run.stderr, new RegExp(`^Nobody can read this, so the update stops: ${path} .*\\n$`))
    assert.ok(!existsSync(join(top, 'list')))
  }
})

test('started through a path with a link in it, it works the same', () => {
  const { top } = picked({}, { 'src/a.ts': 'spawn(x)\n' })
  symlinkSync(fork, join(top, 'link'))
  for (const [program, ...rest] of [['pick.mjs', top, 'old', 'new', join(top, 'list')], ['linux/pins.mjs']]) {
    const run = spawnSync(process.execPath, [join(top, 'link', program), ...rest], { encoding: 'utf8' })
    assert.notEqual(run.stdout + run.stderr, '', `${program} says nothing`)
  }
  assert.ok(existsSync(join(top, 'list')))
})

test('the list names both commits, and its fingerprint changes with each word', () => {
  const { top, git, newer, fingerprint } = picked({}, { 'src/a.ts': 'spawn(x)\n' })
  const run = spawnSync(process.execPath, [join(fork, 'pick.mjs'), top, 'old', 'new', join(top, 'list')], { encoding: 'utf8' })
  assert.equal(run.status, 0, run.stderr)
  const list = JSON.parse(readFileSync(join(top, 'list'), 'utf8'))
  assert.deepEqual([list.newer, list.fingerprint], [git('rev-parse', 'new').trim(), fingerprint])
  assert.equal(newer, list.newer)
  const { fingerprint: said, ...read } = list
  assert.equal(createHash('sha256').update(JSON.stringify(read)).digest('hex'), said, 'a reader can count it again from the list')
  assert.notEqual(picked({}, { 'src/a.ts': 'spawn(y)\n' }).fingerprint, fingerprint)
  const again = spawnSync(process.execPath, [join(fork, 'pick.mjs'), top, 'old', 'new', join(top, 'list')], { encoding: 'utf8' })
  assert.equal(again.status, 1, 'an older list stays')
})

test('a new line that takes a program out of a left-out file is picked, and a language program is read like any other', () => {
  const result = picked({}, { 'src/a.ts': "import { a } from './__tests__/help'\n", 'src/b.ts': "import { b } from '@/x.test-fixture'\n", 'src/c.ts': "import { c } from './c.json'\n", 'src/i18n/d.ts': 'spawn(x)\n', 'src/i18n/de.json': '"secret"\n' })
  assert.deepEqual(kinds(result), { 'src/a.ts': ['left'], 'src/b.ts': ['left'], 'src/i18n/d.ts': ['program'] })
})

test('no program of the real release uses a file that the picker leaves out', () => {
  const orca = join(fork, '../orca')
  // Only checks, measurements and test helpers of Orca, which no build of ours starts.
  const known = /^config\/(vitest|scripts\/(test-runtime|preflight|runtime-verification|mobile-web\/check-entry|worktree-storage|native-build\/windows\/benchmark-|desktop-build\/scanner-smoke-fixture))|^src\/.*(fixtures?|test-harness)(\.tsx?|\/[^/]*)$/
  const files = execFileSync('git', ['-C', orca, 'ls-files', '-z'], { encoding: 'utf8', maxBuffer: 2 ** 28 }).split('\0').filter((path) => /\.[cm]?[jt]sx?$/.test(path) && !why(path))
  assert.ok(files.length > 20000)
  assert.deepEqual(files.filter((path) => !known.test(path) && takes(path, readFileSync(join(orca, path), 'utf8')).some((to) => existsSync(join(orca, to)))), [])
})
