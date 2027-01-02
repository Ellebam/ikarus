import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'

const fork = dirname(dirname(fileURLToPath(import.meta.url)))

function world(seams, own = {}) {
  const root = mkdtempSync(join(tmpdir(), 'ikarus-apply-'))
  after(() => rmSync(root, { recursive: true }))
  const put = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true })
    writeFileSync(join(root, path), text)
  }
  cpSync(join(fork, 'apply.mjs'), join(root, 'fork/apply.mjs'))
  cpSync(join(fork, 'brand.json'), join(root, 'fork/brand.json'))
  cpSync(join(fork, 'calls.json'), join(root, 'fork/calls.json'))
  put('tree/src/a.ts', "const keep = 1\n  const id = 'theirs'\nsame()\nsame()\n")
  mkdirSync(join(root, 'fork/seam'), { recursive: true })
  for (const [name, seam] of Object.entries(seams)) {
    put(`fork/seam/${name}.json`, JSON.stringify({ reason: 'r', test: 't', ...seam }))
  }
  for (const [path, text] of Object.entries(own)) put(`fork/own/${path}`, text)
  const run = (tree = 'tree', cwd = root) =>
    spawnSync(process.execPath, [join(root, 'fork/apply.mjs'), tree], { cwd, encoding: 'utf8' })
  return { root, run, read: (path) => readFileSync(join(root, 'tree', path), 'utf8') }
}

test('one line is replaced with its indentation, and a second run changes nothing', () => {
  const w = world({ id: { file: 'src/a.ts', line: "const id = 'theirs'", text: ["const id = '%id%'", 'more()'] } })
  for (let round = 0; round < 2; round++) {
    const result = w.run()
    assert.equal(result.status, 0, result.stderr)
    assert.equal(
      w.read('src/a.ts'),
      "const keep = 1\n  const id = 'ae.ikarus.desktop'\n  more()\nsame()\nsame()\n"
    )
  }
})

test('a text that keeps the line it stands at is put in once', () => {
  const w = world({ guard: { file: 'src/a.ts', line: 'const keep = 1', text: ['guard()', 'const keep = 1'] } })
  w.run()
  assert.equal(w.run().status, 0)
  assert.equal(w.read('src/a.ts').match(/guard\(\)/g).length, 1)
})

test('one of several equal lines is chosen by its number', () => {
  const w = world({ second: { file: 'src/a.ts', line: 'same()', hit: [2, 2], text: 'other()' } })
  for (let round = 0; round < 2; round++) {
    assert.equal(w.run().status, 0)
    assert.match(w.read('src/a.ts'), /same\(\)\nother\(\)\n$/)
  }
})

test('a moved line stops with the name of the change and leaves the tree alone', () => {
  const w = world({
    good: { file: 'src/a.ts', line: 'const keep = 1', text: 'const keep = 2' },
    moved: { file: 'src/a.ts', line: 'const gone = 1', text: 'const gone = 2' }
  })
  const before = w.read('src/a.ts')
  const result = w.run()
  assert.equal(result.status, 1)
  assert.match(result.stderr, /moved: .*src\/a\.ts/)
  assert.equal(w.read('src/a.ts'), before)
})

test('equal lines without a number, unknown words and own files outside a folder ikarus are refused', () => {
  const cases = [
    [{ twice: { file: 'src/a.ts', line: 'same()', text: 'other()' } }, {}, /twice: .*2 times/],
    [{ word: { file: 'src/a.ts', line: 'const keep = 1', text: '%nothing%' } }, {}, /word: .*nothing/],
    [{}, { 'src/a.ts': 'ours' }, /src\/a\.ts/]
  ]
  for (const [seams, own, message] of cases) {
    const result = world(seams, own).run()
    assert.equal(result.status, 1)
    assert.match(result.stderr, message)
  }
})

test('own files and the names arrive in the tree', () => {
  const w = world({}, { 'src/shared/ikarus/x.ts': 'export const x = 1\n' })
  assert.equal(w.run().status, 0)
  assert.equal(w.read('src/shared/ikarus/x.ts'), 'export const x = 1\n')
  assert.match(w.read('src/shared/ikarus/brand.ts'), /"id": "ae\.ikarus\.desktop"/)
  assert.match(w.read('src/shared/ikarus/calls.ts'), /OFF = \[\s+"\*\.orca\.dev"/)
})

test('the untouched release in this repository is never changed', () => {
  const w = world({ id: { file: 'src/a.ts', line: "const id = 'theirs'", text: 'ours()' } })
  cpSync(join(w.root, 'tree'), join(w.root, 'orca'), { recursive: true })
  cpSync(join(w.root, 'tree'), join(w.root, 'other/orca'), { recursive: true })
  symlinkSync('orca', join(w.root, 'link'))
  writeFileSync(join(w.root, 'orca.lock'), '')
  const before = w.read('../orca/src/a.ts')
  for (const [tree, cwd] of [['orca'], ['./orca/'], ['link'], [join(w.root, 'orca')], ['.', join(w.root, 'orca')]]) {
    const result = w.run(tree, cwd)
    assert.equal(result.status, 1, tree)
    assert.match(result.stderr, /orca\/ holds the release as its makers ship it, give a copy outside this repository/)
    assert.equal(w.read('../orca/src/a.ts'), before)
  }
  // Another folder of that name is fine.
  assert.equal(w.run('other/orca').status, 0)
  assert.match(w.read('../other/orca/src/a.ts'), /ours\(\)/)
})

test('a copy named orca beside a copy of fork takes our changes, as in the container of the server', () => {
  const w = world({ id: { file: 'src/a.ts', line: "const id = 'theirs'", text: 'ours()' } })
  cpSync(join(w.root, 'tree'), join(w.root, 'orca'), { recursive: true })
  const result = w.run(join(w.root, 'orca'), join(w.root, 'orca'))
  assert.equal(result.status, 0, result.stderr)
  assert.match(w.read('../orca/src/a.ts'), /ours\(\)/)
})
