import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { rename } from './names.mjs'

const tree = { 'src/a.test.ts': "join(home, '.orca-remote') // .orca-remote", 'src/testing/b.ts': '~/.orca-remote/x', 'src/c.test.ts': "'.orca', '.orca-remote2', 'x.orca'" }
const name = { from: '.orca-remote', to: '.ikarus-remote', places: 3, files: 2 }

test('a name is replaced as a whole word in each test, or only in the named ones', () => {
  assert.deepEqual(rename([name], tree), { 'src/a.test.ts': "join(home, '.ikarus-remote') // .ikarus-remote", 'src/testing/b.ts': '~/.ikarus-remote/x' })
  const home = { from: '.orca', to: '.ikarus', places: 1, files: 1, only: ['src/c.test.ts'] }
  assert.deepEqual(rename([home], { ...tree, 'src/d.test.ts': "'.orca'" }), { 'src/c.test.ts': "'.ikarus', '.orca-remote2', 'x.orca'" })
})

test('another number of places or files stops the run, so a new release cannot slip past the list', () => {
  for (const wrong of [{ places: 2 }, { places: 4 }, { files: 1 }]) assert.throws(() => rename([{ ...name, ...wrong }], tree), /\.orca-remote stands in 3 places of 2 test files/)
  assert.throws(() => rename([name], { ...tree, 'src/new.test.ts': '.orca-remote' }), /4 places of 3/)
})

test('the list maps folders only, each name of Orca to the same one with ikarus', () => {
  for (const { from, to, places, files } of JSON.parse(readFileSync(new URL('names.json', import.meta.url), 'utf8'))) {
    assert.match(`${from} ${to}`, /^\.orca([\w-]*) \.ikarus\1$/)
    assert.ok(places >= files && files > 0, from)
  }
})
