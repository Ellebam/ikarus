// What one job of the build hands to the next one, with invented files: node --test fork/test/handover.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, readlinkSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'

const fork = dirname(dirname(fileURLToPath(import.meta.url)))
const sum = (bytes) => createHash('sha256').update(bytes).digest('hex')
const RULES = { common: { folders: ['out'], files: ['out/**/*.{js,json}', 'out/LICENSE', 'out/Kit/Current'], programs: ['out/main/index.js'] } }

function world(rules = RULES) {
  const root = mkdtempSync(join(tmpdir(), 'ikarus-handover-'))
  after(() => rmSync(root, { recursive: true }))
  const put = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true })
    writeFileSync(join(root, path), text)
  }
  // The program reads only the rules beside it, so a test gets its own copy.
  put('fork/handover.json', JSON.stringify(rules))
  cpSync(join(fork, 'handover.mjs'), join(root, 'fork/handover.mjs'))
  put('from/out/main/index.js', 'run()')
  put('from/out/main/data.json', '{}')
  put('from/out/LICENSE', '')
  put('from/out/Kit/A/a.js', 'a')
  put('from/not-asked/secret.js', 'x')
  symlinkSync('A', join(root, 'from/out/Kit/Current'))
  chmodSync(join(root, 'from/out/main/index.js'), 0o755)
  const run = (...args) => spawnSync(process.execPath, [join(root, 'fork/handover.mjs'), ...args], { encoding: 'utf8' })
  const give = () => run('give', 'common', join(root, 'from'), join(root, 'box'))
  const sums = (text) => ['files', 'list'].map((name) => new RegExp(`^${name}=([0-9a-f]{64})$`, 'm').exec(text)?.[1])
  const take = (wanted, to = 'to') => run('take', 'common', join(root, 'box'), join(root, to), ...wanted)
  /** Somebody who can write into the box also fits the sums, so only the rules are left to stop him. */
  const forge = (change) => {
    const list = readFileSync(join(root, 'box/list'), 'utf8').trim().split('\n').map((line) => JSON.parse(line))
    let files = readFileSync(join(root, 'box/files'))
    const add = (path, text, mode = 0o644) => {
      const bytes = Buffer.from(text)
      list.push({ path, mode, size: bytes.length, sum: sum(bytes) })
      files = Buffer.concat([files, bytes])
    }
    change(list, add)
    writeFileSync(join(root, 'box/files'), files)
    writeFileSync(join(root, 'box/list'), `${list.map((entry) => JSON.stringify(entry)).join('\n')}\n`)
    return [sum(files), sum(readFileSync(join(root, 'box/list')))]
  }
  return { root, put, give, take, sums, forge, at: (path) => join(root, path) }
}
const given = (w) => {
  const result = w.give()
  assert.equal(result.status, 0, result.stderr)
  return w.sums(result.stdout)
}
const stops = (result, message, what) => {
  assert.equal(result.status, 1, what ?? result.stdout)
  assert.match(result.stderr, message)
  assert.equal(result.stderr.trim().split('\n').length, 1, 'one clear sentence')
}

test('the next job gets exactly the files of the list, with their rights and links', () => {
  const w = world()
  const result = w.take(given(w))
  assert.equal(result.status, 0, result.stderr)
  assert.equal(readFileSync(w.at('to/out/main/index.js'), 'utf8'), 'run()')
  assert.equal(statSync(w.at('to/out/main/index.js')).mode & 0o777, 0o755)
  assert.equal(statSync(w.at('to/out/main/data.json')).mode & 0o777, 0o644)
  assert.equal(readlinkSync(w.at('to/out/Kit/Current')), 'A')
  assert.equal(readFileSync(w.at('to/out/LICENSE'), 'utf8'), '')
  assert.deepEqual(readdirSync(w.at('to')), ['out'])
})

test('a file that no rule names stops the job that gives it', () => {
  const w = world()
  w.put('from/out/main/helper', 'a program')
  stops(w.give(), /out\/main\/helper is not in fork\/handover\.json/)
})

test('every file that stands on no list is named in one go, so nobody repairs them one by one', () => {
  const w = world()
  w.put('from/out/main/helper', 'a program')
  w.put('from/out/main/other.bin', 'x')
  w.put('from/out/main/hidden.js', Buffer.concat([Buffer.from('7f454c46', 'hex'), Buffer.alloc(20)]))
  const result = w.give()
  assert.equal(result.status, 1)
  const lines = result.stderr.trim().split('\n')
  assert.equal(lines.length, 3, result.stderr)
  for (const name of ['helper', 'other.bin', 'hidden.js']) assert.ok(lines.some((line) => line.startsWith(`out/main/${name} `)), name)
  assert.ok(!existsSync(w.at('box/list')), 'no list was written')
})

test('a folder that is missing stops the job that gives it', () => {
  const w = world()
  rmSync(w.at('from/out'), { recursive: true })
  stops(w.give(), /out is missing/)
})

test('a file that no rule names stops the next job too, also with fitting sums', () => {
  const w = world()
  given(w)
  const wanted = w.forge((_, add) => add('out/main/helper', 'a program'))
  stops(w.take(wanted), /out\/main\/helper is not in fork\/handover\.json/)
  assert.ok(!existsSync(w.at('to')), 'nothing was written')
})

test('a gone or changed handover stops with one sentence', () => {
  const gone = world()
  const wanted = given(gone)
  rmSync(gone.at('box'), { recursive: true })
  stops(gone.take(wanted), /is not there/)
  for (const name of ['files', 'list']) {
    const w = world()
    const sums = given(w)
    writeFileSync(w.at(`box/${name}`), Buffer.concat([readFileSync(w.at(`box/${name}`)), Buffer.from('\n')]))
    stops(w.take(sums), /is not the one that the job before made/)
    assert.ok(!existsSync(w.at('to')), 'nothing was written')
  }
  const none = world()
  given(none)
  stops(none.take([]), /usage/)
  stops(none.take(['', '']), /usage/)
})

test('no path and no link leads outside', () => {
  for (const path of ['../evil.js', '/evil.js', 'out/../../evil.js', 'out//evil.js', 'out/./evil.js', 'out\\evil.js', 'out/evil.js\u0000.js']) {
    const w = world({ common: { folders: ['out'], files: ['**/*'], programs: ['out/main/index.js'] } })
    given(w)
    stops(w.take(w.forge((_, add) => add(path, 'x'))), /leads outside or has a strange name/)
    assert.ok(!existsSync(w.at('evil.js')))
  }
  for (const link of ['../../../evil', '/etc', 'A/../../..', '', '.']) {
    const w = world()
    given(w)
    stops(w.take(w.forge((list) => { list.find((entry) => entry.link).link = link })), /leads outside or has a strange name/)
  }
  const w = world()
  symlinkSync('../../../../etc', w.at('from/out/Kit/B'))
  stops(w.give(), /out\/Kit\/B/)
})

test('a place that is listed twice, or a folder that is a file too, stops', () => {
  for (const path of ['out/main/index.js', 'OUT/main/index.js', 'out/main/index.js/a.js']) {
    const w = world({ common: { folders: ['out'], files: ['**/*'], programs: ['out/main/index.js'] } })
    given(w)
    stops(w.take(w.forge((_, add) => add(path, 'x'))), /twice/)
  }
})

test('a file whose bytes are not those of the list stops', () => {
  const w = world()
  given(w)
  const wanted = w.forge((list) => { list.find((entry) => entry.path === 'out/main/data.json').sum = sum('other') })
  stops(w.take(wanted), /out\/main\/data\.json/)
  const short = world()
  given(short)
  stops(short.take(short.forge((list) => { list.find((entry) => entry.path === 'out/main/data.json').size = 1 })), /out\//)
})

test('a place with files in it is not written over', () => {
  const w = world()
  const wanted = given(w)
  w.put('to/out/main/index.js', 'older')
  stops(w.take(wanted), /out is there already/)
  assert.equal(readFileSync(w.at('to/out/main/index.js'), 'utf8'), 'older')
})

test('a program stops on both sides when it is not named as one, whatever its file is called', () => {
  const programs = { 'of a Mac': 'cffaedfe', 'of a Mac for two kinds': 'cafebabe', 'of Linux': '7f454c46', 'of Windows': '4d5a9000' }
  for (const [what, start] of Object.entries(programs)) {
    const bytes = Buffer.concat([Buffer.from(start, 'hex'), Buffer.alloc(20)])
    const w = world()
    w.put('from/out/main/data.js', bytes)
    stops(w.give(), /out\/main\/data\.js is a program/)
    const next = world()
    given(next)
    stops(next.take(next.forge((list, add) => add('out/main/data.js', bytes))), /out\/main\/data\.js is a program/, what)
  }
  const w = world()
  chmodSync(w.at('from/out/main/data.json'), 0o755)
  stops(w.give(), /out\/main\/data\.json is a program/)
  const next = world()
  given(next)
  stops(next.take(next.forge((list) => { list.find((entry) => entry.path === 'out/main/data.json').mode = 0o755 })), /out\/main\/data\.json is a program/)
})
