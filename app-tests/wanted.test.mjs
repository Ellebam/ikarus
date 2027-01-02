import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { entries } from './verdict.mjs'

test('each entry of wanted.json names its reason, its tests and changes of ours that exist', () => {
  const wanted = JSON.parse(readFileSync(new URL('wanted.json', import.meta.url), 'utf8'))
  for (const { changes, reason, guard, tests } of wanted) {
    assert.ok(reason?.length > 20 && changes?.length && Object.keys(tests ?? {}).length, JSON.stringify(changes))
    for (const change of changes) assert.ok(/^fork\/seam\//.test(change) && existsSync(new URL(`../${change}`, import.meta.url)), change)
    // What the test protects needs a test of ours for our own version, or the plain word that there is none yet.
    assert.ok(guard === undefined || guard === 'not guarded yet' || existsSync(new URL(`../${guard}`, import.meta.url)), guard)
    for (const [file, names] of Object.entries(tests)) assert.ok(names.length && names.every(Boolean), file)
  }
  const all = entries(wanted).map(({ file, test: name }) => `${file} > ${name}`)
  assert.deepEqual(all.filter((one, index) => all.indexOf(one) !== index), [], 'each test stands there once')
})
