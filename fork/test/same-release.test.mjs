// Three files name the release of Orca that Ikarus is built from. They must say the same.
import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { test } from 'node:test'

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), 'utf8')
const lock = Object.fromEntries([...read('orca.lock').matchAll(/^(\w+) = "(.*)"$/gm)].map(([, key, value]) => [key, value]))

test('the build takes the release that orca.lock names', () => {
  const { tag, commit } = JSON.parse(read('fork/brand.json')).base
  assert.deepEqual({ tag, commit }, { tag: lock.release, commit: lock.commit })
})

test("the makers' app for the Mac belongs to the same release", { skip: !existsSync(new URL('../mac/orca.json', import.meta.url)) }, () => {
  assert.match(JSON.parse(read('fork/mac/orca.json')).file, new RegExp(`-${lock.release.slice(1).replaceAll('.', '\\.')}-`))
})
