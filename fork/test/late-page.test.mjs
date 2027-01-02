// The build of Orca refuses an app that loads a whole page at its start. So only the small files of the door may load there.
import assert from 'node:assert/strict'
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import path from 'node:path'
import test from 'node:test'

const fork = path.join(import.meta.dirname, '..')
const window = path.join(fork, 'own/src/renderer/src')
const seams = readdirSync(path.join(fork, 'seam'), { recursive: true }).filter((name) => name.endsWith('.json')).map((name) => JSON.parse(readFileSync(path.join(fork, 'seam', name), 'utf8')))
const fileOf = (place) => ['.ts', '.tsx'].map((end) => place + end).find((file) => existsSync(file))
// A type is gone in the build, and import() loads later.
const loads = (text) => [...text.matchAll(/^(?:import|export)\s+(?!type\b)(?:[^'"]*?from\s+)?['"](\.[^'"]+)['"]/gm)].map(([, from]) => from)

test('only the door of our pages is loaded when the app starts', () => {
  const todo = seams.filter(({ file }) => file.startsWith('src/renderer/src/')).flatMap(({ file, text }) =>
    loads([text].flat().join('\n')).map((from) => fileOf(path.join(window, path.dirname(file).slice('src/renderer/src'.length), from))).filter(Boolean))
  const seen = new Set()
  while (todo.length > 0) {
    const file = todo.pop()
    if (seen.has(file)) continue
    seen.add(file)
    todo.push(...loads(readFileSync(file, 'utf8')).map((from) => fileOf(path.join(path.dirname(file), from))).filter(Boolean))
  }
  const names = [...seen].map((file) => path.relative(window, file)).sort()
  assert.deepEqual(names, ['NeedsYouButton.tsx', 'NeedsYouRailButton.tsx', 'OurPage.tsx', 'door.ts'].map((name) => `ikarus/door/${name}`))
})
