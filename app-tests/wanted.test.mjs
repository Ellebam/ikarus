import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { faults } from './verdict.mjs'

test('each entry of wanted.json names its reason, its tests and changes of ours that exist', () => {
  const wanted = JSON.parse(readFileSync(new URL('wanted.json', import.meta.url), 'utf8'))
  assert.deepEqual(faults(wanted, fileURLToPath(new URL('..', import.meta.url))), [])
})
