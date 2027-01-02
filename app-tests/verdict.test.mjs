import assert from 'node:assert/strict'
import { test } from 'node:test'
import { proven, read, red, verdict } from './verdict.mjs'

/** A result as Vitest writes it: { file: { test: status } }, or a text for a file that did not load. */
const result = (files) => read({
  testResults: Object.entries(files).map(([name, tests]) => typeof tests === 'string'
    ? { name: `/work/orca/${name}`, status: 'failed', message: tests, assertionResults: [] }
    : { name: `/work/orca/${name}`, status: 'passed', message: '', assertionResults: Object.entries(tests).map(([fullName, status]) => ({ fullName, status, failureMessages: status === 'failed' ? [`no ${fullName}\n at x`] : [] })) })
}, '/work/orca')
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
