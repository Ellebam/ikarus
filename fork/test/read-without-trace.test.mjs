// SQLite writes two files beside a database that it only reads. Ikarus reads the ones of agents without that.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import test from 'node:test'
import { fileURLToPath, pathToFileURL } from 'node:url'

const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const load = (file) => import(pathToFileURL(path.join(tree, 'src', file)).href)
const { BRAND, NAMES_OF_ORCA } = await load('shared/ikarus/brand.ts')
const { keepSharedFiles } = await load('shared/ikarus/keep-shared-files.ts')
const { withoutTrace } = await load('main/ikarus/read-without-trace.ts')

const home = fs.realpathSync(fs.mkdtempSync(path.join(tmpdir(), 'ikarus-read-')))
const folder = path.join(home, '.codex')
const file = path.join(folder, 'state.sqlite')
fs.mkdirSync(folder)
const agent = new DatabaseSync(file)
agent.exec('pragma journal_mode=wal; create table t(a); insert into t values (1)')
agent.close()
const removeHome = fs.rmSync.bind(fs, home, { recursive: true, force: true })
const removeFile = fs.unlinkSync
const copyFile = fs.copyFileSync
const write = fs.writeFileSync
test.after(() => { removeHome.call(fs) })
keepSharedFiles(BRAND, { sets: [fs], path, home, account: home, temp: tmpdir(), names: NAMES_OF_ORCA, proc: { env: {}, platform: 'linux' }, url: fileURLToPath, say: () => {} })

const beside = () => fs.readdirSync(folder).sort().map((name) => `${name} ${fs.statSync(path.join(folder, name)).size}`)
function count(place, seen = () => {}) {
  const db = new DatabaseSync(place, { readOnly: true })
  const { n } = db.prepare('select count(*) n from t').get()
  seen()
  db.close()
  return n
}

test('the database of an agent is read and nothing appears beside it', () => {
  const before = beside()
  let during
  assert.equal(count(withoutTrace(file, true), () => (during = beside())), 1)
  assert.deepEqual(during, before)
  assert.deepEqual(beside(), before)
  count(file)
  assert.notDeepEqual(beside(), before, 'the plain way leaves files, so this test can see them')
  for (const end of ['-wal', '-shm']) removeFile(`${file}${end}`)
})

test('what a running agent has just written is read too', () => {
  const running = new DatabaseSync(file)
  running.exec('insert into t values (2)')
  const before = beside()
  assert.equal(count(withoutTrace(file, true)), 2)
  assert.deepEqual(beside(), before)
  running.close()
})

test('newest entries that cannot be read without a trace are an error and never left out', () => {
  const running = new DatabaseSync(file)
  running.exec('insert into t values (3)')
  const copy = path.join(folder, 'copied.sqlite')
  for (const end of ['', '-wal']) copyFile(`${file}${end}`, `${copy}${end}`)
  running.close()
  for (const shm of [undefined, '']) {
    if (shm !== undefined) write(`${copy}-shm`, shm)
    const before = beside()
    assert.throws(() => withoutTrace(copy, true), { code: 'ERR_SQLITE_ERROR', message: /newest entries/ })
    assert.deepEqual(beside(), before)
  }
  for (const end of ['', '-wal', '-shm']) removeFile(`${copy}${end}`)
})

test('a database of an agent is never opened to write, and one of ours is opened as before', () => {
  assert.throws(() => withoutTrace(file, false), { code: 'EROFS' })
  for (const [place, readOnly] of [[path.join(home, 'project/a.db'), true], [path.join(home, '.ikarus/a.db'), false], [':memory:', false], ['', false]]) {
    assert.equal(withoutTrace(place, readOnly), place)
  }
})

test('the app opens databases in one place, and the others read no file of an agent', () => {
  // Only these three, because the packages beside them hold links that lead in circles.
  const found = ['main', 'cli', 'shared']
    .flatMap((part) => fs.readdirSync(path.join(tree, 'src', part), { recursive: true }).map((name) => `${part}/${name}`))
    .filter((name) => /\.(ts|mts|cts|js|cjs|mjs)$/.test(name) && !/\.test\.|fixture|test-database/.test(name))
    .filter((name) => /new (\w+\.)?DatabaseSync\(/.test(fs.readFileSync(path.join(tree, 'src', name), 'utf8')))
  // The rest opens a copy it has made, a file in the folder of the app, a file without such neighbours, or asks us too.
  assert.deepEqual(found.sort(), [
    'main/ai-vault/scanners/opencode/reader-transport/opencode-wsl-runtime-preparation.ts',
    'main/browser/cookies/chromium/prepare-import.ts',
    'main/browser/cookies/sources/source-sites/browser-cookie-source-sites.ts',
    'main/browser/cookies/staging/browser-cookie-staged-import.ts',
    'main/imessage/imessage-worker.ts',
    'main/imessage/messages-snapshot.ts',
    'main/native-chat/agent-session-journal/database/journal-checkpoint-worker-source.ts',
    'main/runtime/orchestration/db/maintenance/orchestration-checkpoint-worker-source.ts',
    'main/runtime/orchestration/db/maintenance/orchestration-db-incremental-conversion.ts',
    'main/sqlite/row-cache/row-cache-wal-checkpoints.ts',
    'main/sqlite/sync-database.ts'
  ])
})
