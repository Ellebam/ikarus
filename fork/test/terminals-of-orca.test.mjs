import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test, { after } from 'node:test'
import { countTerminalsOfOrca } from '../own/src/shared/ikarus/count-terminals-of-orca.ts'

const now = 1_000_000
const row = (pid, terminals, updatedAt = now) => JSON.stringify({ schemaVersion: 1, pid, terminals, updatedAt })

function folder(files) {
  const dir = mkdtempSync(join(tmpdir(), 'ikarus-count-'))
  after(() => rmSync(dir, { recursive: true }))
  for (const [name, text] of Object.entries(files)) writeFileSync(join(dir, name), text)
  return dir
}
const count = (dir) => countTerminalsOfOrca(dir, { now, isAlive: (pid) => pid !== 13, staleAfterMs: 1000 })

test('the terminals of every living helper of Orca count', () => {
  assert.equal(count(folder({ '11.json': row(11, 4), '12.json': row(12, 3) })), 7)
})

test('dead, old, foreign and broken files count nothing and stay where they are', () => {
  const files = {
    '13.json': row(13, 9),
    '14.json': row(14, 9, now - 5000),
    '15.json': row(99, 9),
    '16.json': '{',
    '17.json': row(17, -2),
    '18.json.tmp': row(18, 9)
  }
  const dir = folder(files)
  assert.equal(count(dir), 0)
  assert.deepEqual(readdirSync(dir).sort(), Object.keys(files).sort())
  for (const [name, text] of Object.entries(files)) assert.equal(readFileSync(join(dir, name), 'utf8'), text)
})

test('without Orca there is nothing to count and no folder is made', () => {
  const dir = mkdtempSync(join(tmpdir(), 'ikarus-count-'))
  after(() => rmSync(dir, { recursive: true }))
  assert.equal(count(join(dir, 'terminals')), 0)
  assert.deepEqual(readdirSync(dir), [])
  mkdirSync(join(dir, 'terminals'))
  assert.equal(count(join(dir, 'terminals')), 0)
})
