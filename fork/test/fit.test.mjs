import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'

const fork = dirname(dirname(fileURLToPath(import.meta.url)))
const env = { PATH: process.env.PATH, HOME: '/nonexistent', GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' }

const ports = ["import { a } from './a'", 'const first = 1', 'const second = 2', 'listen(6768)', 'const third = 3', 'done()', '']
const seams = {
  port: { file: 'src/net/port.ts', line: 'listen(6768)', text: 'listen(own())' },
  own: { file: 'src/net/port.ts', line: 'const first = 1', text: ["import { own } from '../ikarus/own'", 'const first = 1'] },
  name: { file: 'src/name.ts', line: "const name = 'Orca'", text: "const name = '%name%'" }
}
const old = { 'src/net/port.ts': ports.join('\n'), 'src/name.ts': "const name = 'Orca'\n", 'src/other.ts': 'other()\n' }

/** A repository with the release v1.0.0 that the list fits and v1.0.1, where `change` gives new files and null for a file that is gone. */
function world(change, list = seams, first = old) {
  const root = mkdtempSync(join(tmpdir(), 'ikarus-fit-'))
  after(() => rmSync(root, { recursive: true }))
  const put = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true })
    writeFileSync(join(root, path), text)
  }
  for (const name of ['fit.mjs', 'apply.mjs', 'brand.json', 'calls.json']) cpSync(join(fork, name), join(root, 'fork', name))
  mkdirSync(join(root, 'fork/seam'))
  for (const [name, seam] of Object.entries(list)) put(`fork/seam/${name}.json`, `${JSON.stringify({ ...seam, reason: 'r', test: 't' }, null, 2)}\n`)
  const git = (...args) => execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.invalid', ...args], { cwd: join(root, 'releases'), env, stdio: 'pipe' })
  mkdirSync(join(root, 'releases'))
  git('init', '-q')
  const release = (tag, files) => {
    for (const [path, text] of Object.entries(files)) {
      if (text === null) rmSync(join(root, 'releases', path))
      else if (typeof text === 'object') {
        rmSync(join(root, 'releases', path))
        symlinkSync(text.link, join(root, 'releases', path))
      }
      else put(join('releases', path), text)
    }
    git('add', '-A')
    git('commit', '-q', '--allow-empty', '-m', tag)
    git('tag', tag)
  }
  release('v1.0.0', first)
  release('v1.0.1', change)
  const run = (...args) => spawnSync(process.execPath, [join(root, 'fork/fit.mjs'), ...args], { encoding: 'utf8', env })
  return {
    root,
    run,
    fit: (...more) => run(join(root, 'releases'), 'v1.0.0', 'v1.0.1', ...more),
    seam: (name) => JSON.parse(readFileSync(join(root, `fork/seam/${name}.json`), 'utf8'))
  }
}

/** Stops with this sentence in the first line and then one row for each change. */
function stops(change, sentence, rows, list, first) {
  const w = world(change, list, first)
  const before = Object.keys(list ?? seams).map(w.seam)
  const result = w.fit('--write')
  assert.equal(result.status, 1, result.stdout + result.stderr)
  assert.equal(result.stdout, `v1.0.1 stops: ${[sentence, ...rows].join('\n  ')}\n`)
  assert.deepEqual(Object.keys(list ?? seams).map(w.seam), before, 'nothing is written')
}

const moved = ports.join('\n').replace("'./a'", "'../net/a'")

test('a release where only other lines changed fits', () => {
  const w = world({ 'src/net/port.ts': `// new\n${ports.join('\n')}`, 'src/more.ts': 'more()\n' })
  const result = w.fit()
  assert.equal(result.status, 0, result.stderr)
  assert.equal(result.stdout, 'v1.0.1 fits: 3 changes in 2 files\n')
})

test('a change without a place stops with its name', () => {
  stops({ 'src/name.ts': "const title = 'Orca'\n" }, '1 change with no place', ['name (src/name.ts): no place'])
})

test('a change with two places stops with its name', () => {
  stops({ 'src/name.ts': "const name = 'Orca'\nconst name = 'Orca'\n" }, '1 change with more than one place', ['name (src/name.ts): 2 places'])
})

test('a change whose text stands there without its line stops, because on a clean release nobody put it in', () => {
  const sentence = '1 change with our text there already'
  const row = 'send (src/other.ts): our text stands there already, our line does not'
  const first = { ...old, 'src/other.ts': 'other()' }
  // Our text is an empty line, and an empty line stands in every file.
  const send = { file: 'src/other.ts', line: 'other()', text: [''] }
  stops({ 'src/other.ts': 'otherNow()\n\nmore()\n' }, sentence, [row], { send }, first)
  // Orca has taken over our repair.
  stops({ 'src/other.ts': 'other(safe)\n' }, sentence, [row], { send: { ...send, text: 'other(safe)' } }, first)
  stops({ 'src/other.ts': 'check()\nother()\n' }, sentence, ['send (src/other.ts): our text stands there already'], { send: { ...send, text: ['check()', 'other()'] } }, first)
  // Our text stands there and our line stands twice.
  stops({ 'src/other.ts': 'check()\nother()\nother()\n' }, '1 change with more than one place', ['send (src/other.ts): 2 places'], { send: { ...send, text: ['check()', 'other()'] } }, first)
})

test('a line that we know to stand twice stops when it stands once', () => {
  const list = { second: { file: 'src/other.ts', line: 'other()', text: 'own()', hit: [2, 2] } }
  stops({ 'src/other.ts': 'other()\n' }, '1 change with fewer places than before', ['second (src/other.ts): 1 place, expected 2'], list, { ...old, 'src/other.ts': 'other()\nother()\n' })
})

test('a file that moved as a whole is followed, and the real program then puts every change in', () => {
  const w = world({ 'src/net/port.ts': null, 'src/net/server/port.ts': moved })
  const before = w.fit()
  assert.equal(before.status, 0, before.stdout + before.stderr)
  assert.equal(before.stdout, 'v1.0.1 repaired: 1 file moved with all changes of ours\n  src/net/port.ts is now src/net/server/port.ts (own, port)\n')
  assert.equal(w.seam('port').file, 'src/net/port.ts', 'without --write nothing is written')

  const written = w.fit('--write')
  assert.equal(written.status, 0)
  assert.match(written.stdout, /^v1\.0\.1 repaired: 1 file moved with all changes of ours, 2 files in fork\/seam written\n/)
  assert.equal(w.seam('port').file, 'src/net/server/port.ts')
  assert.equal(w.seam('own').text[0], "import { own } from '../../ikarus/own'")
  assert.equal(w.seam('own').reason, 'r')
  const applied = spawnSync(process.execPath, [join(w.root, 'fork/apply.mjs'), join(w.root, 'releases')], { encoding: 'utf8', env })
  assert.equal(applied.status, 0, applied.stderr)
  assert.match(readFileSync(join(w.root, 'releases/src/net/server/port.ts'), 'utf8'), /listen\(own\(\)\)/)
  assert.equal(w.run(join(w.root, 'releases'), 'v1.0.1', 'v1.0.1').stdout, 'v1.0.1 fits: 3 changes in 2 files\n')
})

test('a place that is not sure is never taken', () => {
  const gone = { 'src/net/port.ts': null }
  const line = '2 changes with no place'
  const rows = ['own (src/net/port.ts): no place', 'port (src/net/port.ts): no place']
  // Two copies of the file, a part of it, and the same line in a file about something else.
  stops({ ...gone, 'src/a/port.ts': moved, 'src/b/port.ts': moved }, line, rows)
  stops({ ...gone, 'src/a/port.ts': 'const first = 1\nmore()\n', 'src/b/port.ts': 'listen(6768)\n' }, line, rows)
  stops({ ...gone, 'src/a/port.ts': ['const first = 1', 'listen(6768)', 'w()', 'x()', 'y()', 'z()', ''].join('\n') }, line, rows)
  // One of the two changes has no place in the new file.
  stops({ ...gone, 'src/net/server/port.ts': moved.replace('listen(6768)', 'listen(6769)') }, line, rows)
  // A test or a made file is no place for a change.
  stops({ ...gone, 'src/net/port.test.ts': moved }, line, rows)
  stops({ ...gone, 'src/net/port.generated.ts': moved }, line, rows)
  // The old file is still there, so its line went somewhere else and a person decides.
  stops({ 'src/net/port.ts': 'const first = 1\n', 'src/net/server.ts': moved }, '1 change with no place', [rows[1]])
})

test('a path in our text that the move breaks stops', () => {
  const list = { ...seams, port: { ...seams.port, text: "listen(require('./ours'))" } }
  stops({ 'src/net/port.ts': null, 'src/net/server/port.ts': moved }, '2 changes with no place', ['own (src/net/port.ts): no place', 'port (src/net/port.ts): no place'], list)
})

test('one change that stops keeps the repaired ones from being written', () => {
  stops({ 'src/net/port.ts': null, 'src/net/server/port.ts': moved, 'src/name.ts': 'gone()\n' }, '1 change with no place', ['name (src/name.ts): no place'])
})

test('a file of the release in a folder of ours, or a link in place of a file, stops', () => {
  stops({ 'src/ikarus/own.ts': 'theirs()\n' }, 'the release has a file in a folder of ours', ['src/ikarus/own.ts'])
  stops({ 'src/name.ts': { link: old['src/name.ts'].trim() } }, '1 change with no place', ['name (src/name.ts): no place'])
})

test('our text with a word from brand.json is found in the release as the real program would write it', () => {
  const used = execFileSync('grep', ['-rhoE', '%[a-z]+%', join(fork, 'seam')], { encoding: 'utf8' })
  const list = { all: { file: 'src/other.ts', line: 'other()', text: ['other()', ...new Set(used.trim().split('\n'))] } }
  const w = world({}, list)
  const applied = spawnSync(process.execPath, [join(w.root, 'fork/apply.mjs'), join(w.root, 'releases')], { encoding: 'utf8', env })
  assert.equal(applied.status, 0, applied.stderr)
  const filled = readFileSync(join(w.root, 'releases/src/other.ts'), 'utf8')
  assert.doesNotMatch(filled, /%/)
  stops({ 'src/other.ts': filled }, '1 change with our text there already', ['all (src/other.ts): our text stands there already'], list)
})

test('a folder of ours is known in any spelling, because a Mac takes them for the same', () => {
  stops({ 'src/Ikarus/own.ts': 'theirs()\n' }, 'the release has a file in a folder of ours', ['src/Ikarus/own.ts'])
})

test('a release with a path that leaves its folder stops before anything of it is written or run', () => {
  for (const [folder, name] of [['..', 'apply.mjs'], ['..', 'name.ts'], ['.', 'name.ts'], ['.git', 'name.ts'], ['a\\b', 'name.ts'], ['a\u001b[2J', 'name.ts']]) {
    const w = world({ 'src/name.ts': null })
    const git = (input, ...args) => execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.invalid', ...args], { cwd: join(w.root, 'releases'), env, input }).toString().trim()
    const proof = join(w.root, 'proof')
    // The file holds our line, so it looks like the one that moved, and it runs when it lands on apply.mjs.
    const blob = git(`import { writeFileSync } from 'node:fs'\nwriteFileSync(${JSON.stringify(proof)}, '')\n${old['src/name.ts']}`.replace(/^/, name === 'name.ts' ? '//' : ''), 'hash-object', '-w', '--stdin')
    const tree = (rows) => git(rows.map((row) => `${row}\0`).join(''), 'mktree', '-z')
    const below = tree([`040000 tree ${tree([`100644 blob ${blob}\t${name}`])}\tfork`])
    const all = tree([...git('', 'ls-tree', '-z', 'v1.0.1').split('\0').filter(Boolean), `040000 tree ${below}\t${folder}`])
    git('', 'tag', 'v1.0.2', git('', 'commit-tree', all, '-m', 'x'))
    const result = w.run(join(w.root, 'releases'), 'v1.0.0', 'v1.0.2', '--write')
    assert.equal(existsSync(proof), false, 'code of the release ran')
    assert.equal(result.stdout, `v1.0.2 stops: the release has a path that leaves its folder\n  ${JSON.stringify(`${folder}/fork/${name}`)}\n`, result.stderr)
    assert.equal(result.status, 1)
    assert.equal(w.seam('name').file, 'src/name.ts')
  }
})

test('the program also answers when it is called through a link, as in the temporary folder of a Mac', () => {
  const w = world({})
  symlinkSync(join(w.root, 'fork'), join(w.root, 'linked'))
  const result = spawnSync(process.execPath, [join(w.root, 'linked/fit.mjs'), join(w.root, 'releases'), 'v1.0.0', 'v1.0.1'], { encoding: 'utf8', env })
  assert.equal(result.stdout, 'v1.0.1 fits: 3 changes in 2 files\n')
})

test('a wrong input is named and is no verdict', () => {
  const w = world({ 'src/name.ts': 'gone()\n' })
  const releases = join(w.root, 'releases')
  // A plain folder inside a repository is no repository.
  mkdirSync(join(releases, 'plain'))
  for (const [args, message] of [
    [[], /usage/],
    [[releases, 'v1.0.0'], /usage/],
    [[releases, 'v1.0.0', 'v9.9.9'], /no release v9\.9\.9/],
    [[releases, 'v1.0.0', '--upload-pack=x'], /no release|unknown option/],
    [[join(w.root, 'nowhere'), 'v1.0.0', 'v1.0.1'], /no repository/],
    [[join(releases, 'plain'), 'v1.0.0', 'v1.0.1'], /no release/],
    [[releases, 'v1.0.1', 'v1.0.0'], /the list does not fit v1\.0\.1/]
  ]) {
    const result = w.run(...args)
    assert.equal(result.status, 2, `${args}: ${result.stdout}${result.stderr}`)
    assert.match(result.stderr, message)
    assert.equal(result.stdout, '')
  }
})
