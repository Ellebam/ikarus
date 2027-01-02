import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'

const fork = dirname(dirname(fileURLToPath(import.meta.url)))
const COMMIT = 'a'.repeat(40)

/** An invented repository with an invented release in orca/. */
function world({ lock = {}, base = {} } = {}) {
  const top = mkdtempSync(join(tmpdir(), 'ikarus-source-'))
  after(() => rmSync(top, { recursive: true }))
  const root = join(top, 'repository')
  const put = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true })
    writeFileSync(join(root, path), text)
  }
  const git = (...args) => execFileSync('git', ['-C', root, '-c', 'user.name=t', '-c', 'user.email=t@example.invalid', '-c', 'commit.gpgsign=false', ...args], { encoding: 'utf8' }).trim()
  const commit = (message) => { git('add', '-A', '-f'); git('commit', '-q', '-m', message); return git('rev-parse', 'HEAD') }
  mkdirSync(root)
  git('init', '-q')
  put('orca/start.sh', '#!/bin/sh\n')
  chmodSync(join(root, 'orca/start.sh'), 0o755)
  put('orca/src/a.txt', 'one\r\n')
  put('orca/.gitignore', 'ignored\n')
  put('orca/ignored', 'the release holds it all the same\n')
  put('orca/.claude/rules.md', 'of the makers\n')
  put('orca/src/two words ä.txt', 'x\n')
  git('add', '-A', '-f')
  const tree = git('write-tree', '--prefix=orca/')
  const held = { release: 'v9.9.9', tag: 'b'.repeat(40), commit: COMMIT, tree, date: '2026-12-31T09:33:53Z', import: 'c'.repeat(40), ...lock }
  put('orca.lock', Object.entries(held).filter(([, value]) => value !== null).map(([key, value]) => `${key} = "${value}"\n`).join(''))
  put('fork/brand.json', JSON.stringify({ base: { tag: 'v9.9.9', commit: COMMIT, ...base } }))
  cpSync(join(fork, 'source.mjs'), join(root, 'fork/source.mjs'))
  const head = commit('start')
  const run = (args, env = {}) => spawnSync(process.execPath, [join(root, 'fork/source.mjs'), ...args], { encoding: 'utf8', cwd: top, env: { ...process.env, ...env } })
  const values = (env) => { const result = run(['values'], env); assert.equal(result.status, 0, result.stderr); return JSON.parse(result.stdout) }
  return { top, root, put, git, commit, run, values, head, tree, folder: join(top, 'release') }
}

const inside = (folder, ...args) => execFileSync('git', ['-C', folder, ...args], { encoding: 'utf8' }).trim()

test('the folder holds the release byte for byte, with rights, ignored files and files of other tools', () => {
  const w = world()
  const result = w.run(['out', w.folder])
  assert.equal(result.status, 0, result.stderr)
  assert.equal(result.stdout, `v9.9.9 is ${COMMIT}, taken from orca/\n`)
  assert.deepEqual(readdirSync(w.folder, { recursive: true }).filter((path) => !path.startsWith('.git/') && path !== '.git').sort(), ['.claude', '.claude/rules.md', '.gitignore', 'ignored', 'src', 'src/a.txt', 'src/two words ä.txt', 'start.sh'])
  assert.equal(readFileSync(join(w.folder, 'src/a.txt'), 'utf8'), 'one\r\n')
  assert.equal(statSync(join(w.folder, 'start.sh')).mode & 0o111, 0o111)
  assert.equal(inside(w.folder, 'rev-parse', 'HEAD^{tree}'), w.tree)
  assert.equal(inside(w.folder, 'status', '--porcelain'), '')
})

test('what lies open in orca/ on the disk never gets into a build', () => {
  const w = world()
  w.put('orca/src/a.txt', 'changed')
  w.put('orca/src/new.txt', 'new')
  rmSync(join(w.root, 'orca/.claude'), { recursive: true })
  assert.equal(w.run(['out', w.folder]).status, 0)
  assert.equal(readFileSync(join(w.folder, 'src/a.txt'), 'utf8'), 'one\r\n')
  assert.ok(!existsSync(join(w.folder, 'src/new.txt')))
  assert.ok(existsSync(join(w.folder, '.claude/rules.md')))
})

test('the folder is the same on every computer, also with settings and variables of a person', () => {
  const w = world()
  const settings = join(w.top, 'settings')
  writeFileSync(settings, '[core]\n\tautocrlf = true\n\thooksPath = /nowhere\n[user]\n\tname = somebody\n')
  const other = join(w.top, 'other')
  assert.equal(w.run(['out', w.folder]).status, 0)
  const result = w.run(['out', other], { GIT_CONFIG_GLOBAL: settings, GIT_AUTHOR_NAME: 'somebody', GIT_DIR: '/nowhere', GIT_INDEX_FILE: '/nowhere' })
  assert.equal(result.status, 0, result.stderr)
  assert.equal(inside(other, 'rev-parse', 'HEAD'), inside(w.folder, 'rev-parse', 'HEAD'))
  assert.equal(readFileSync(join(other, 'src/two words ä.txt'), 'utf8'), 'x\n')
})

test('the four values name the release, its tree, our commit and our changes', () => {
  const w = world()
  assert.deepEqual(w.values({ GITHUB_SHA: 'f'.repeat(40) }), { release: 'v9.9.9', releaseCommit: COMMIT, tree: w.tree, commit: w.head, changes: w.git('rev-parse', 'HEAD:fork'), open: [] })
})

test('a change of ours gives another value, and the release keeps its own', () => {
  const w = world()
  const before = w.values()
  w.put('fork/seam/x.json', '{}')
  const head = w.commit('ours')
  const now = w.values()
  assert.equal(now.commit, head)
  assert.notEqual(now.changes, before.changes)
  assert.equal(now.tree, before.tree)
})

test('a file that Git ignores is named too, because it goes into the build like the others', () => {
  const w = world()
  w.put('.gitignore', '.DS_Store\ntmp/\n')
  w.commit('ignore')
  w.put('fork/own/.DS_Store', 'x')
  w.put('fork/own/src/tmp/left.ts', 'x')
  w.put('tmp/outside.ts', 'x')
  assert.deepEqual(w.values().open, ['fork/own/.DS_Store', 'fork/own/src/tmp/left.ts'])
})

test('open changes of ours are named, and nothing outside fork/', () => {
  const w = world()
  w.put('fork/brand.json', `${readFileSync(join(w.root, 'fork/brand.json'), 'utf8')}\n`)
  w.put('fork/own/new file ä.ts', '')
  w.put('README.md', '')
  w.put('orca/src/a.txt', 'changed')
  assert.deepEqual(w.values().open, ['fork/brand.json', 'fork/own/new file ä.ts'])
})

test('a commit that changes orca/ stops both commands and leaves no folder', () => {
  const w = world()
  w.put('orca/src/a.txt', 'changed')
  w.commit('wrong')
  for (const args of [['out', w.folder], ['values']]) {
    const result = w.run(args)
    assert.equal(result.status, 1)
    assert.match(result.stderr, /^orca\/ is not v9\.9\.9 any more: its tree is [0-9a-f]{40}, and orca\.lock names/)
  }
  assert.ok(!existsSync(w.folder))
})

test('the two places that name the release must agree', () => {
  for (const base of [{ tag: 'v9.9.8' }, { commit: 'd'.repeat(40) }]) {
    const w = world({ base })
    const result = w.run(['out', w.folder])
    assert.equal(result.status, 1)
    assert.match(result.stderr, /^fork\/brand\.json names .* and orca\.lock names v9\.9\.9 at a{40}\n$/)
    assert.ok(!existsSync(w.folder))
  }
})

test('a lock without a value stops', () => {
  for (const [key, text] of [['commit', /names no commit/], ['tree', /names no tree/], ['date', /no date/]]) {
    const w = world({ lock: { [key]: null } })
    const result = w.run(['out', w.folder])
    assert.equal(result.status, 1)
    assert.match(result.stderr, text)
  }
})

test('a folder with files is refused and keeps them', () => {
  const w = world()
  mkdirSync(w.folder)
  writeFileSync(join(w.folder, 'mine'), 'x')
  const result = w.run(['out', w.folder])
  assert.equal(result.status, 1)
  assert.match(result.stderr, /is not empty/)
  assert.deepEqual(readdirSync(w.folder), ['mine'])
})

test('a checkout without the files of the release says so and fetches nothing', () => {
  const w = world()
  const clone = join(w.top, 'clone')
  w.git('config', 'uploadpack.allowFilter', 'true')
  execFileSync('git', ['clone', '-q', '--filter=blob:none', '--sparse', `file://${w.root}`, clone])
  execFileSync('git', ['-C', clone, 'sparse-checkout', 'set', 'fork'])
  const result = spawnSync(process.execPath, [join(clone, 'fork/source.mjs'), 'out', w.folder], { encoding: 'utf8' })
  assert.equal(result.status, 1)
  assert.match(result.stderr, /^\d+ files of orca\/ could not be written, such as .*Does this clone hold the folder orca\?\n$/)
  assert.ok(!existsSync(w.folder))
})

test('a wrong call says how it goes', () => {
  const w = world()
  for (const args of [[], ['out'], ['out', w.folder, 'more'], ['values', 'more'], ['other']]) {
    const result = w.run(args)
    assert.equal(result.status, 1)
    assert.match(result.stderr, /^usage: /)
  }
})

test('no build of ours fetches the source of the release from its makers', () => {
  const builds = [
    ...readdirSync(join(fork, '../.github/workflows')).map((name) => join('../.github/workflows', name)),
    ...readdirSync(join(fork, '../app-tests')).map((name) => join('../app-tests', name)),
    ...readdirSync(fork, { recursive: true }).filter((name) => /(\.sh|Dockerfile)$/.test(name))
  ]
  assert.ok(builds.includes('linux/Dockerfile') && builds.includes(join('../app-tests', 'Dockerfile')) && builds.includes(join('../.github/workflows', 'fork-mac.yml')))
  const { repository } = JSON.parse(readFileSync(join(fork, 'brand.json'), 'utf8')).base
  const fetches = builds.filter((name) => {
    const text = readFileSync(join(fork, name), 'utf8')
    return (/\bb(ase)?\.repository\b/.test(text) || text.includes(repository)) && /\bgit\b.*\b(fetch|clone)\b/.test(text)
  })
  assert.deepEqual(fetches, [], 'fork/fetch.sh takes it out of orca/')
})
