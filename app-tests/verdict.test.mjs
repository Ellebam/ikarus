import assert from 'node:assert/strict'
import { test } from 'node:test'
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { belongs, faults, proven, read, red, verdict } from './verdict.mjs'

/** A result as Vitest writes it: { file: { test: status } }, or a text for a file that did not load. */
const result = (files, outside) => read({
  testResults: Object.entries(files).map(([name, tests]) => typeof tests === 'string'
    ? { name: `/work/orca/${name}`, status: 'failed', message: tests, assertionResults: [] }
    : { name: `/work/orca/${name}`, status: 'passed', message: '', assertionResults: Object.entries(tests).map(([fullName, status]) => ({ fullName, status, failureMessages: status === 'failed' ? [`no ${fullName}\n at x`] : [] })) })
}, '/work/orca', outside)
const names = (list) => list.map((one) => `${one.file} > ${one.test}`)

test('red with our changes and green without them counts', () => {
  const ours = result({ 'a.test.ts': { one: 'failed', two: 'passed' } })
  const found = verdict({ ours, base: result({ 'a.test.ts': { one: 'passed', two: 'passed' } }), again: ours, wanted: [] })
  assert.deepEqual(names(found.counts), ['a.test.ts > one'])
  assert.equal(found.counts[0].message, 'no one')
})

test('red without our changes too does not count', () => {
  const ours = result({ 'a.test.ts': { one: 'failed' } })
  const found = verdict({ ours, base: ours, again: ours, wanted: [] })
  assert.deepEqual([names(found.counts), names(found.without)], [[], ['a.test.ts > one']])
})

test('green at the second try with our changes is chance and has its own list', () => {
  const green = result({ 'a.test.ts': { one: 'passed' } })
  const found = verdict({ ours: result({ 'a.test.ts': { one: 'failed' } }), base: green, again: green, wanted: [] })
  assert.deepEqual([names(found.counts), names(found.chance)], [[], ['a.test.ts > one']])
})

test('a file that does not load counts once, and not when it does not load without us either', () => {
  const ours = result({ 'a.test.ts': 'cannot find x\n at y' })
  const base = result({ 'a.test.ts': { one: 'passed' } })
  assert.deepEqual(names(verdict({ ours, base, again: ours, wanted: [] }).counts), ['a.test.ts > (the whole file)'])
  assert.deepEqual(names(verdict({ ours, base: ours, again: ours, wanted: [] }).counts), [])
})

test('a clean-up that fails after the tests counts beside a red test, and hides no other test', () => {
  const hook = (one) => read({ testResults: [{ name: '/work/orca/a.test.ts', status: 'failed', message: 'Hook timed out\n at x', assertionResults: [{ fullName: 'one', status: one, failureMessages: ['x'] }] }] }, '/work/orca')
  const base = result({ 'a.test.ts': { one: 'passed' } })
  const wanted = [{ file: 'a.test.ts', test: 'one', reason: 'our name' }]
  const found = verdict({ ours: hook('failed'), base, again: hook('failed'), wanted })
  assert.deepEqual([names(found.counts), names(found.wanted)], [['a.test.ts > (the whole file)'], ['a.test.ts > one']])
  assert.equal(found.counts[0].message, 'Hook timed out')
  const red = result({ 'a.test.ts': { one: 'failed' } })
  assert.deepEqual(names(verdict({ ours: red, base: hook('passed'), again: red, wanted: [] }).counts), ['a.test.ts > one'])
  assert.deepEqual(names(verdict({ ours: red, base: hook('skipped'), again: red, wanted: [] }).without), ['a.test.ts > one'], 'it never ran there')
})

test('a test that the other runs do not know counts, because nobody saw it green', () => {
  const ours = result({ 'a.test.ts': { one: 'failed' } })
  assert.deepEqual(names(verdict({ ours, base: result({ 'a.test.ts': { two: 'passed' } }), again: result({}), wanted: [] }).counts), ['a.test.ts > one'])
})

test('a test inside a file that does not load without us is red there too', () => {
  const ours = result({ 'a.test.ts': { one: 'failed' } })
  assert.deepEqual(names(verdict({ ours, base: result({ 'a.test.ts': 'broken' }), again: ours, wanted: [] }).without), ['a.test.ts > one'])
})

test('a skipped test is not green', () => {
  const ours = result({ 'a.test.ts': { one: 'failed' } })
  assert.deepEqual(names(verdict({ ours, base: result({ 'a.test.ts': { one: 'skipped' } }), again: ours, wanted: [] }).counts), ['a.test.ts > one'])
})

test('a wanted change stands on the list, and an entry that is green again must go', () => {
  const ours = result({ 'a.test.ts': { one: 'failed', two: 'passed' } })
  const base = result({ 'a.test.ts': { one: 'passed', two: 'passed' } })
  const wanted = ['one', 'two'].map((name) => ({ file: 'a.test.ts', test: name, reason: 'our name' }))
  const found = verdict({ ours, base, again: ours, wanted: [...wanted, { file: 'b.test.ts', test: 'not in this part', reason: 'our name' }] })
  assert.deepEqual([names(found.counts), names(found.wanted), names(found.old)], [[], ['a.test.ts > one'], ['a.test.ts > two']])
})

test('two tests with one name are red when one of them is', () => {
  const twice = read({ testResults: [{ name: '/work/orca/a.test.ts', assertionResults: [{ fullName: 'one', status: 'failed', failureMessages: ['x'] }, { fullName: 'one', status: 'passed' }] }] }, '/work/orca')
  assert.equal(red(twice).length, 1)
})

test('a wanted red test stays one only when it is green without the changes that its entry names', () => {
  const wanted = ['one', 'two', 'three'].map((name) => ({ file: 'a.test.ts', test: name, reason: 'our name' }))
  const found = proven(wanted, result({ 'a.test.ts': { one: 'passed', two: 'failed' } }))
  assert.deepEqual([names(found.wanted), names(found.counts)], [['a.test.ts > one'], ['a.test.ts > two', 'a.test.ts > three']])
  assert.match(found.counts[0].message, /also without the changes/)
})

test('an error outside of the tests counts when the release does not have the same one', () => {
  const error = (message) => result({ 'a.test.ts': { one: 'passed' } }, [{ file: '/work/orca/a.test.ts', message }])
  const [ours, other, green] = [error('x is not defined\n at y'), error('socket closed'), result({ 'a.test.ts': { one: 'passed' } })]
  const lists = (base, again) => {
    const found = verdict({ ours, base, again, wanted: [] })
    return [found.counts, found.without, found.chance].map((list) => list.length)
  }
  assert.match(red(ours)[0].test, /outside of its tests.*x is not defined$/)
  assert.deepEqual(lists(green, ours), [1, 0, 0])
  assert.deepEqual(lists(other, ours), [1, 0, 0], 'another error of the release hides nothing')
  assert.deepEqual(lists(ours, ours), [0, 1, 0])
  assert.deepEqual(lists(green, green), [0, 0, 1])
  assert.deepEqual(lists(green, other), [1, 0, 0], 'a text that differs each time is no chance')
})

test('a change belongs to an entry only when it alone keeps the test red', () => {
  const some = ['one', 'two', 'three'].map((name) => ({ file: 'a.test.ts', test: name, reason: 'our name' }))
  const found = belongs(some, 'fork/seam/a.json', result({ 'a.test.ts': { one: 'failed', two: 'passed' } }))
  assert.deepEqual(names(found), ['a.test.ts > two', 'a.test.ts > three'])
  assert.match(found[0].message, /fork\/seam\/a\.json does not belong/)
})

test('an entry without a reason, or with a change or a test file that does not exist, is refused', () => {
  const root = mkdtempSync(join(tmpdir(), 'wanted-'))
  mkdirSync(join(root, 'fork/seam'), { recursive: true })
  for (const file of ['a.test.ts', 'fork/seam/a.json']) writeFileSync(join(root, file), '')
  const good = { changes: ['fork/seam/a.json'], reason: 'The test expects the old name.', tests: { 'a.test.ts': ['one'] } }
  const wrong = (change) => faults([{ ...good, ...change }], root, root)
  assert.deepEqual(wrong({}), [])
  for (const reason of [undefined, '', ' '.repeat(25)]) assert.match(wrong({ reason }).join(), /no reason/)
  assert.match(wrong({ changes: [] }).join(), /names no change/)
  assert.match(wrong({ changes: ['fork/seam/gone.json'] }).join(), /fork\/seam\/gone\.json/)
  assert.match(wrong({ tests: { 'gone.test.ts': ['one'] } }).join(), /gone\.test\.ts/)
  assert.match(wrong({ tests: { fork: ['one'] } }).join(), /names fork/)
  assert.match(wrong({ tests: undefined }).join(), /names no test/)
  assert.match(wrong({ guard: 'fork/test/gone.mjs' }).join(), /fork\/test\/gone\.mjs/)
  assert.match(faults([good, good], root, root).join(), /twice/)
})
