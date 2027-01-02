// Two made-up lists and what the comparison says about them.
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import fs from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { compareNews, report } from '../compare-news.mjs'

const T = Date.UTC(2027, 0, 1, 12)
const row = (n, more = {}) => ({ at: T + n * 1000 + 40_000, kind: 'comment', outcome: 'would start', automationId: 'a', ruleId: 'r', key: `comment:${n}`, subject: 'acme/tool#5', url: `https://github.com/acme/tool/issues/5#${n}`, occurredAt: T + n * 1000, ...more })
const run = (n, more = {}, event = {}) => ({ id: `run-${n}`, automationId: 'a', trigger: 'event', createdAt: T + n * 1000 + 3000, event: { source: 'github', event: 'comment', key: `other form ${n}`, subject: 'acme/tool#5', url: `https://github.com/acme/tool/issues/5#${n}`, occurredAt: T + n * 1000, text: 'secret words', actor: 'somebody', ...event }, ...more })
const listens = [{ at: T - 1000, kind: 'look', outcome: 'read again' }, { at: T + 9e6, kind: 'look', outcome: 'read again' }]
const say = (rows, runs) => report(compareNews([...listens, ...rows], runs))

test('the same news in two forms are the same', () => {
  const text = say([row(1), row(20)], [run(20), run(1)])
  assert.match(text, /both: 2, only Ikarus: 0, only Orca: 0/)
  assert.match(text, /Ikarus 40\.0 s, Orca 3\.0 s/)
})

test('each difference is named with its reason, and no text and no person', () => {
  const text = say(
    [row(1), row(50, { outcome: 'skipped', reason: 'sender is the owner' }), { at: T, kind: 'issue_closed', outcome: 'not heard', automationId: 'b', reason: 'Ikarus does not hear this kind yet' }, { at: T, kind: 'look', outcome: 'missed', place: 'acme/tool', reason: 'more than 1000 news since the last look' }],
    [run(50), run(90), run(70, { automationId: 'b' }, { event: 'issue_closed', url: undefined })]
  )
  assert.match(text, /both: 0, only Ikarus: 1, only Orca: 3/)
  assert.match(text, /only Ikarus: comment .*#1 automation a$/m)
  assert.match(text, /only Orca: comment .*#50 automation a \(sender is the owner\)/)
  assert.match(text, /only Orca: comment .*#90 automation a \(not on the list\)/)
  assert.match(text, /only Orca: issue_closed .* automation b \(Ikarus does not hear this kind yet\)/)
  assert.match(text, /missed by Ikarus: acme\/tool more than 1000/)
  assert.doesNotMatch(text, /secret words|somebody/)
})

test('twice in one list and once in the other is a difference', () => {
  assert.match(say([row(1)], [run(1), run(1)]), /both: 1, only Ikarus: 0, only Orca: 1/)
  assert.match(say([row(1), row(1)], [run(1)]), /both: 1, only Ikarus: 1, only Orca: 0/)
})

test('another automation, another kind, a start by hand and the time before the first look do not count as the same', () => {
  assert.match(say([row(1)], [run(1, { automationId: 'b' })]), /both: 0/)
  assert.match(say([row(1)], [run(1, {}, { event: 'issue_opened' })]), /both: 0/)
  assert.match(say([], [run(1, { trigger: 'manual' }), run(-5000)]), /only Orca: 0/)
})

test('two comments in one second are two', () => {
  assert.match(say([row(1)], [run(1, {}, { url: 'https://github.com/acme/tool/issues/6#9', subject: 'acme/tool#6' })]), /both: 0/)
})

test('the program reads the two files as Ikarus and Orca write them', (t) => {
  const folder = fs.mkdtempSync(path.join(process.env.TMPDIR ?? tmpdir(), 'compare-'))
  t.after(() => fs.rmSync(folder, { recursive: true }))
  const [list, history] = ['heard.jsonl', 'runs.json'].map((name) => path.join(folder, name))
  const program = fileURLToPath(new URL('../compare-news.mjs', import.meta.url))
  fs.writeFileSync(list, [...listens, row(1)].map((one) => `${JSON.stringify(one)}\n`).join(''))
  fs.writeFileSync(history, JSON.stringify({ ok: true, result: { runs: [run(1)] } }))
  assert.match(execFileSync(process.execPath, [program, list, history], { encoding: 'utf8' }), /both: 1/)
  fs.writeFileSync(history, JSON.stringify({ ok: true, result: { runs: [] } }))
  assert.equal(spawnSync(process.execPath, [program, list, history]).status, 1)
  fs.writeFileSync(history, '{"ok":false}')
  assert.equal(spawnSync(process.execPath, [program, list, history]).status, 2)
})
