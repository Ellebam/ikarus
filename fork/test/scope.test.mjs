// Which change gets a build for the Mac: node --test fork/test/scope.test.mjs
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'

const script = join(dirname(dirname(fileURLToPath(import.meta.url))), 'scope.sh')
/** A pull request as GitHub checks it out: the first parent is main. Returns the answer for the build and the one for the start beside Orca. */
function both(files, event = 'pull_request', ours = 'true', moved = {}) {
  const root = mkdtempSync(join(tmpdir(), 'ikarus-scope-'))
  after(() => rmSync(root, { recursive: true }))
  const git = (...args) => execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.invalid', '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null', ...args], { cwd: root, stdio: 'pipe' })
  git('init', '-q')
  const put = (path) => {
    mkdirSync(dirname(join(root, path)), { recursive: true })
    writeFileSync(join(root, path), 'x\n'.repeat(50))
  }
  Object.keys(moved).forEach(put)
  git('add', '-A')
  git('commit', '-q', '--allow-empty', '-m', 'main')
  for (const [from, to] of Object.entries(moved)) {
    put(to)
    git('rm', '-q', from)
  }
  files.forEach(put)
  git('add', '-A')
  git('commit', '-q', '--allow-empty', '-m', 'change')
  return execFileSync(script, [event, ours], { cwd: root, encoding: 'utf8' }).trim().split('\n')
}
const answer = (...all) => both(...all)[0]

test('a change that the app is built from gets a build', () => {
  for (const path of ['fork/names.mjs', 'fork/seam/calls/a.json', 'fork/own/mobile/ikarus/a.png', 'fork/seam/phone/a.json', 'fork/brand.json', 'orca/src/main/index.ts', 'orca/README.md', 'orca.lock', '.github/workflows/fork-mac.yml']) assert.equal(answer([path]), 'build=yes', path)
  assert.equal(answer(['fork/test/a.test.mjs', 'fork/names.mjs', ...Array.from({ length: 3000 }, (_, i) => `docs/${i}.md`)]), 'build=yes')
})
test('a change of tests, pages or other programs gets none', () => {
  for (const files of [['fork/test/a.test.mjs'], ['fork/phone/build.sh', 'fork/phone/test/faults.mjs'], ['fork/linux/run.sh'], ['fork/guides.mjs', 'fork/guides/guides.json', 'fork/guides/pages/a.mdx'], ['fork/icon/README.md'], ['crates/a.rs'], ['x/fork/a.mjs'], ['x/orca/a.ts'], ['docs/orca.lock'], []]) assert.equal(answer(files), 'build=no', files.join())
})
test('a merge to main gets the checks on Linux and no build', () => {
  assert.equal(answer(['fork/names.mjs'], 'push'), 'build=no')
})
test('a pull request from outside never gets one, and a start by hand always does', () => {
  assert.equal(answer(['fork/names.mjs'], 'pull_request', 'false'), 'build=no')
  assert.equal(answer([], 'workflow_dispatch', 'true'), 'build=yes')
  assert.equal(answer([], 'workflow_dispatch', 'false'), 'build=no')
})
test('the start beside Orca takes several minutes more, so a pull request gets it only for a change of that part', () => {
  const beside = (...all) => both(...all)[1]
  for (const path of ['fork/mac/sign.json', 'fork/mac/beside.sh', 'fork/brand.json', '.github/workflows/fork-mac.yml']) assert.equal(beside([path]), 'beside=yes', path)
  assert.deepEqual(both(['fork/a.mjs', 'fork/mac/sign.sh']), ['build=yes', 'beside=yes'], 'the order of the files does not matter')
  for (const path of ['fork/names.mjs', 'fork/seam/calls/a.json', 'fork/own/a.ts']) assert.deepEqual(both([path]), ['build=yes', 'beside=no'], path)
  for (const [files, event, ours] of [[['fork/mac/sign.sh'], 'push', 'true'], [['fork/mac/sign.sh'], 'pull_request', 'false'], [['docs/a.md'], 'pull_request', 'true']]) assert.deepEqual(both(files, event, ours), ['build=no', 'beside=no'], event)
  assert.equal(beside([], 'workflow_dispatch', 'true'), 'beside=yes')
})
test('a file that leaves a folder counts there, and a name may hold any letter', () => {
  assert.deepEqual(both([], 'pull_request', 'true', { 'fork/own/a.ts': 'fork/test/a.ts' }), ['build=yes', 'beside=no'])
  for (const to of ['fork/linux/x.sh', 'docs/x.sh']) assert.deepEqual(both([], 'pull_request', 'true', { 'fork/mac/x.sh': to }), ['build=yes', 'beside=yes'], to)
  assert.deepEqual(both(['fork/own/größe.ts']), ['build=yes', 'beside=no'])
  assert.deepEqual(both(['fork/mac/größe "1".sh']), ['build=yes', 'beside=yes'])
})
test('a start by hand that would do nothing stops at once and says why', () => {
  const start = (env) => {
    const { status, stdout, stderr } = spawnSync(script, ['workflow_dispatch', 'true'], { encoding: 'utf8', env: { PATH: process.env.PATH, ...env } })
    return status === 0 ? stdout : stderr
  }
  const main = { REF: 'refs/heads/main', SIGN: 'real' }
  for (const env of [{}, { SIGN: 'trial', REF: 'refs/heads/b', PUBLIC: 'false' }, main, { ...main, RELEASE: '1.2.3' }, { ...main, RELEASE: '1.2.3-rc.1', PUBLIC: 'true' }]) assert.equal(start(env), 'build=yes\nbeside=yes\n', JSON.stringify(env))
  assert.match(start({ SIGN: 'real', REF: 'refs/heads/b' }), /^Stopped: sign=real works only on main\n$/)
  assert.match(start({ ...main, SIGN: 'trial', RELEASE: '1.2.3' }), /^Stopped: a release needs sign=real\n$/)
  for (const RELEASE of ['v1.2.3', '1.2', '1.2.3\nx']) assert.match(start({ ...main, RELEASE }), /^Stopped: a version has the form 1\.2\.3\n$/, RELEASE)
  assert.match(start({ ...main, PUBLIC: 'true' }), /^Stopped: public=true needs a version in release\n$/)
})
test('a repository that git cannot compare stops and does not skip the Mac without a word', () => {
  const root = mkdtempSync(join(tmpdir(), 'ikarus-scope-'))
  after(() => rmSync(root, { recursive: true }))
  execFileSync('git', ['init', '-q'], { cwd: root })
  execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.invalid', '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null', 'commit', '-q', '--allow-empty', '-m', 'alone'], { cwd: root })
  const { status, stdout } = spawnSync(script, ['pull_request', 'true'], { cwd: root, encoding: 'utf8' })
  assert.notEqual(status, 0)
  assert.equal(stdout, '')
})
