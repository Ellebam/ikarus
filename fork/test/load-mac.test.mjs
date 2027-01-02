// What the build for the Mac loads before its network closes: node --test fork/test/load-mac.test.mjs
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'
import { loadAll, placeOf } from '../mac/load.mjs'

const fork = dirname(dirname(fileURLToPath(import.meta.url)))
const list = JSON.parse(readFileSync(join(fork, 'mac/load.json'), 'utf8'))
const sum = (text) => createHash('sha256').update(text).digest('hex')
const folder = () => {
  const made = mkdtempSync(join(tmpdir(), 'ikarus-load-'))
  after(() => rmSync(made, { recursive: true }))
  return made
}
const asked = []
const server = createServer((request, answer) => {
  asked.push(request.url)
  if (request.url.endsWith('/gone')) answer.statusCode = 404
  answer.end('bytes')
})
await new Promise((done) => server.listen(0, '127.0.0.1', done))
after(() => server.close())
const at = (path) => `http://127.0.0.1:${server.address().port}${path}`

test('the list fits the release in orca', () => {
  const lock = readFileSync(join(fork, '../orca/pnpm-lock.yaml'), 'utf8')
  assert.ok(lock.includes(`\n  electron@${list.electron}:\n`), `orca has another Electron than ${list.electron}, so fork/mac/load.json needs new files`)
  assert.ok(lock.includes('\n  app-builder-lib@26.15.3:\n'), 'orca has another packer, so look which 7zip it takes')
  const pin = readFileSync(join(fork, '../orca/src/shared/node-runtime/node-runtime-pin.ts'), 'utf8')
  const node = pin.match(/archive: '(node-v([\d.]+)-darwin-arm64\.tar\.gz)',\s*archiveSha256: '([0-9a-f]{64})'/)
  assert.ok(node, 'orca names its own Node in another way, so look what it takes')
  assert.deepEqual(list.files.find(({ place }) => place.startsWith('node/')), { address: `https://nodejs.org/dist/v${node[2]}/${node[1]}`, sha256: node[3], place: `node/${node[1]}` })
  for (const { address } of list.files.slice(0, 2)) assert.ok(address.includes(`/v${list.electron}/`), address)
  for (const { address, sha256 } of list.files) assert.ok(address.startsWith('https://') && /^[0-9a-f]{64}$/.test(sha256), address)
})
test('the archive of Electron lies where its own loader looks', () => {
  assert.equal(placeOf({ address: 'https://a.b/c/file.zip', place: 'electron/@address/file.zip' }), `electron/${sum('https://a.b/c')}/file.zip`)
})
test('a file with the right checksum is loaded once', async () => {
  const to = folder()
  const one = { files: [{ address: at('/x/right'), sha256: sum('bytes'), place: 'a/b' }] }
  await loadAll(to, one)
  await loadAll(to, one)
  assert.equal(readFileSync(join(to, 'a/b'), 'utf8'), 'bytes')
  assert.deepEqual(asked.filter((path) => path === '/x/right'), ['/x/right'])
  writeFileSync(join(to, 'a/b'), 'changed')
  await loadAll(to, one)
  assert.equal(readFileSync(join(to, 'a/b'), 'utf8'), 'bytes')
})
test('another file or none stops the build and leaves nothing behind', async () => {
  for (const [path, sha256, said] of [['/x/other', sum('no'), /has the checksum/], ['/x/gone', sum('bytes'), /answer 404/]]) {
    const to = folder()
    await assert.rejects(loadAll(to, { files: [{ address: at(path), sha256, place: 'a/b' }] }), said)
    assert.ok(!existsSync(join(to, 'a/b')) && readdirSync(to).length === 0)
  }
})
