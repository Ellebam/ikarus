import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { appendFileSync, cpSync, mkdirSync, mkdtempSync, renameSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { filesSafeToShareWorker } from '../orca/config/scripts/test-runtime/execution-policy/vitest-shared-worker-files.mjs'
import { ALONE, alone, changedInRelease, imports, near, parts, triedToo, untested, warning } from './reach.mjs'

const folder = (files) => {
  const root = mkdtempSync(join(tmpdir(), 'reach-'))
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true })
    writeFileSync(join(root, path), text)
  }
  return root
}
const root = folder({
  'fork/seam/port/one.json': '{"file":"src/a.ts"}',
  'fork/own/src/main/ikarus/b.ts': '',
  'fork/seam/port/started.json': '{"file":"config/start.sh"}',
  'fork/seam/port/beside.json': '{"file":"config/start.sh"}',
  'app-tests/wanted.json': '[{"changes":["fork/seam/port/started.json"],"reason":"y","tests":{"src/w.test.ts":["x"]}}]'
})

test('a change of ours names its file in the release', () => {
  assert.deepEqual(changedInRelease(root, ['fork/seam/port/one.json', 'fork/own/src/main/ikarus/b.ts', 'fork/calls.json', 'app-tests/wanted.json']),
    ['src/a.ts', 'src/main/ikarus/b.ts', 'src/shared/ikarus/calls.ts', 'src/w.test.ts'])
})
test('a changed file brings the tests that wanted.json names for one of its changes, also when they only start the program', () => {
  for (const path of ['started', 'beside']) assert.deepEqual(changedInRelease(root, [`fork/seam/port/${path}.json`]), ['config/start.sh', 'src/w.test.ts'], path)
})
test('a changed file of our own brings all tests of the list, because files of the release on the list may use it', () => {
  const wanted = [{ tests: { 'src/w.test.ts': ['x'] } }, { tests: { 'src/v.test.ts': ['x'], 'src/w.test.ts': ['y'] } }]
  for (const file of ['src/main/ikarus/b.ts', 'src/shared/ikarus/calls.ts']) assert.deepEqual(triedToo(wanted, ['src/a.ts', file]), ['src/w.test.ts', 'src/v.test.ts'])
  assert.deepEqual(triedToo(wanted, ['src/a.ts', 'mobile/ikarus/c.ts']), [])
})
test('what the tests never see reaches nothing', () => {
  assert.deepEqual(changedInRelease(root, ['fork/mac/build.sh', 'fork/pages/open-page.mjs', 'fork/handover.json', 'fork/source.mjs', 'fork/WORKER.md', 'fork/fetch.sh', 'fork/test/a.test.mjs', 'docs/x.md', 'app-tests/reach.test.mjs']), [])
})
test('when it is not clear, all tests run', () => {
  for (const path of ['fork/brand.json', 'fork/apply.mjs', 'fork/new.mjs', 'app-tests/unit.mjs', 'fork/seam/port/taken-away.json', 'fork/own/src/main/ikarus/taken-away.ts', 'orca/src/a.ts', 'orca.lock']) {
    assert.equal(changedInRelease(root, ['fork/seam/port/one.json', path]), null, path)
  }
})
test('a test is near when it is few imports away, on every way the release writes them', () => {
  const tree = folder({
    'src/shared/a.ts': '',
    'src/main/b.ts': "import { x } from '#shared/a'",
    'src/main/c.ts': "export * from './b'",
    'src/main/a.test.ts': "vi.mock('../shared/a')",
    'src/main/b.test.ts': "const b = await import('./b')",
    'src/main/c.test.ts': "import './c'",
    'src/renderer/src/d.test.tsx': "import a from '@/../../shared/a.js'",
    'src/main/other.test.ts': "import './other'"
  })
  const files = ['src/shared/a.ts', 'src/main/b.ts', 'src/main/c.ts', 'src/main/a.test.ts', 'src/main/b.test.ts', 'src/main/c.test.ts', 'src/renderer/src/d.test.tsx', 'src/main/other.test.ts']
  assert.deepEqual(near(imports(tree, files), ['src/shared/a.ts'], 1), ['src/main/a.test.ts', 'src/renderer/src/d.test.tsx'])
  assert.deepEqual(near(imports(tree, files), ['src/shared/a.ts'], 3), ['src/main/a.test.ts', 'src/main/b.test.ts', 'src/main/c.test.ts', 'src/renderer/src/d.test.tsx'])
  assert.deepEqual(near(imports(tree, files), ['src/main/other.test.ts'], 1), ['src/main/other.test.ts'])
})
test('a test file that switches our guard on gets a process of its own, by the rule of Orca itself', () => {
  const guard = 'src/shared/ikarus/stop-at-foreign-folders.ts'
  const text = "import { it } from 'vitest'\nimport '../cli/index'"
  const tests = { 'src/cli/far.test.ts': "import { it } from 'vitest'\nimport '../main/a'", 'src/main/near.test.ts': text, 'src/main/other.test.ts': "import { it } from 'vitest'\nimport './b'" }
  const files = { [guard]: '', 'src/shared/ikarus/check.ts': "import './stop-at-foreign-folders'", 'src/cli/index.ts': "import '#shared/ikarus/check'", 'src/main/a.ts': "import '../cli/index'", 'src/main/b.ts': '', ...tests }
  const tree = folder(files)
  const shared = () => [...filesSafeToShareWorker(tree, Object.keys(tests))].sort()
  assert.deepEqual(shared(), Object.keys(tests).sort())
  const found = alone(imports(tree, Object.keys(files)))
  assert.deepEqual(found, ['src/cli/far.test.ts', 'src/main/near.test.ts'])
  for (const file of found) appendFileSync(join(tree, file), ALONE)
  assert.deepEqual(shared(), ['src/main/other.test.ts'])
  assert.throws(() => alone(new Map()), /stop-at-foreign-folders/)
})
test('all tests run in six parts, reached ones in one, and none starts no machine', () => {
  assert.equal(parts(null, 'HEAD^1').length, 6)
  assert.deepEqual(parts(['src/a.ts'], 'HEAD^1'), ['--since=HEAD^1'])
  assert.deepEqual(parts([], 'HEAD^1'), [])
})
test('the list of changed files names both ends of a rename, and a change that went to another file', () => {
  const seam = (file, text) => JSON.stringify({ file, line: 'a', text, reason: 'a long reason that stays the same', test: 'x' }, null, 2)
  const repository = folder({ 'fork/seam/a.json': seam('src/a.ts', '1'), 'fork/seam/b.json': seam('src/b.ts', '1'), 'app-tests/none': '' })
  cpSync(new URL('changed.sh', import.meta.url), join(repository, 'app-tests/changed.sh'))
  const git = (...rest) => execFileSync('git', ['-C', repository, '-c', 'user.name=t', '-c', 'user.email=t@example.invalid', ...rest])
  const list = () => execFileSync(join(repository, 'app-tests/changed.sh'), ['HEAD'], { encoding: 'utf8' }).split('\n').filter(Boolean)
  git('init', '-q')
  git('add', '.')
  git('commit', '-qm', 'a')
  writeFileSync(join(repository, 'fork/seam/a.json'), seam('src/a.ts', '2'))
  assert.deepEqual(list(), ['fork/seam/a.json'])
  writeFileSync(join(repository, 'fork/seam/a.json'), seam('src/c.ts', '1'))
  assert.deepEqual(list(), ['fork/seam/a.json', 'moved'])
  git('checkout', '-q', '.')
  renameSync(join(repository, 'fork/seam/b.json'), join(repository, 'fork/seam/c.json'))
  git('add', '.')
  assert.deepEqual(list(), ['fork/seam/b.json', 'fork/seam/c.json'])
  // Git does not know these yet. The container gets the first one, and never the notes of a worker.
  writeFileSync(join(repository, 'fork/seam/new.json'), seam('src/n.ts', '1'))
  writeFileSync(join(repository, 'notes.md'), '')
  assert.deepEqual(list(), ['fork/seam/b.json', 'fork/seam/c.json', 'fork/seam/new.json'])
})
test('our changed files that reach no test are named, and only ours', () => {
  const paths = ['fork/seam/port/one.json', 'fork/own/src/main/ikarus/b.ts', 'fork/mac/build.sh', 'docs/x.md']
  const names = untested(root, paths, (files) => files.filter((file) => file === 'src/a.ts'))
  assert.deepEqual(names, ['fork/own/src/main/ikarus/b.ts', 'fork/mac/build.sh'])
  assert.match(warning(names), /green says nothing.*\n- fork\/own\/src\/main\/ikarus\/b\.ts\n- fork\/mac\/build\.sh/)
  assert.equal(warning([]), '')
})
