import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

const read = (path) => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'))

test('the server for notices is set to the id that our phone app is built with', () => {
  assert.equal(read('../seam/notices/app.json').text, `apnsTopic: '${read('../own/mobile/ikarus/builds.json').builds.prod.id}',`)
})
