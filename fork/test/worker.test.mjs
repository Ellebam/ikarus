// The guide for workers names places in the release. After a new release each of them must still be there.
import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'

const fork = dirname(dirname(fileURLToPath(import.meta.url)))
const orca = join(fork, '..', 'orca')
const guide = readFileSync(join(fork, 'WORKER.md'), 'utf8')
const rows = guide.split('\n').filter((line) => /^\| .* \| `src\//.test(line)).map((line) => {
  const [, piece, file, at] = line.split('|').map((cell) => cell.trim().replaceAll('`', ''))
  return { piece, file, at }
})

test('the guide has a place for each of the five pieces', () => {
  const pieces = new Set(rows.map((row) => row.piece.toLowerCase().split(/[ ,]/)[0]))
  assert.deepEqual([...pieces].sort(), ['call', 'command', 'job', 'page', 'setting'])
})

for (const { piece, file, at } of rows) {
  test(`${piece}: ${file} has its line once`, () => {
    const lines = readFileSync(join(orca, file), 'utf8').split('\n')
    assert.equal(lines.filter((line) => line.trim() === at).length, 1, at)
  })
}

test('each link leads to a file', () => {
  const links = [...guide.matchAll(/\]\(([^)#]+)(?:#[^)]*)?\)/g)].map(([, link]) => link).filter((link) => !link.startsWith('http'))
  assert.ok(links.length > 0)
  for (const link of links) {
    assert.ok(existsSync(join(fork, link)), link)
  }
})
