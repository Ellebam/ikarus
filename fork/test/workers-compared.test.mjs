// The states of workers from the events of the app against the watch of today: IKARUS_TREE=<changed release> node --test fork/test/workers-compared.test.mjs
// All states are invented, and a stand-in plays the command `ikarus`.
import assert from 'node:assert/strict'
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import { tmpdir } from 'node:os'
import path from 'node:path'
import test from 'node:test'
import { pathToFileURL } from 'node:url'

const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const at = (file) => pathToFileURL(path.join(tree, file)).href
registerHooks({
  resolve: (name, context, next) => next(name.startsWith('#shared/') ? at(`src/shared/${name.slice(8)}.ts`) : context.parentURL?.endsWith('.ts') && name.startsWith('.') ? `${name}.ts` : name, context),
  load: (url, context, next) =>
    url.endsWith('.ts')
      ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) }
      : next(url, context)
})
const { appWords, compareWorkers, watchWords } = await import(at('src/main/ikarus/workers-compared.ts'))
const { lookAtWorkers, watchWorkers } = await import(at('src/main/ikarus/worker-watch.ts'))

const NOW = Date.now()
const MINUTE = 60_000
const heard = (folder, state, { minutes = 0, tool = 'claude', ...more } = {}) => ({ worktreeId: `garden::/garden/${folder}`, agentType: tool, state, connectionId: null, receivedAt: NOW, evidenceObservedAt: NOW - minutes * MINUTE, ...more })
const seen = (folder, state, more = {}) => ({ workspace: `/garden/${folder}`, tool: 'claude', live: true, state, wait: null, progressMinutes: 0, runningCommand: null, ...more })
const compare = (app, watch, later = app) => compareWorkers(appWords(app, NOW), watchWords(watch), appWords(later, NOW), NOW)

test('the same states give no difference, and one that differs is written down', () => {
  const app = [heard('beans', 'working'), heard('herbs', 'waiting'), heard('roses', 'blocked'), heard('seeds', 'done'), heard('shed', 'working', { tool: 'antigravity' }), heard('pond', 'working', { minutes: 20 })]
  const watch = [seen('beans', 'working'), seen('herbs', 'working', { wait: 'interactive' }), seen('roses', 'blocked', { wait: 'unknown' }), seen('seeds', 'done', { wait: 'unknown' }), seen('shed', 'working', { tool: 'agy' }), seen('pond', 'working', { progressMinutes: 16 })]
  assert.deepEqual(compare(app, watch), { at: NOW, compared: { claude: 5, agy: 1 }, moved: 0, differences: [] })
  watch[2] = seen('roses', 'working')
  assert.deepEqual(compare(app, watch).differences, [{ tool: 'claude', folder: '/garden/roses', app: 'waits', watch: 'works' }])
})

test('a worker that only one side knows, or that is quiet on one side, is a difference', () => {
  const words = (app, watch) => compare(app, watch).differences.map((one) => [one.app, one.watch])
  assert.deepEqual(words([heard('beans', 'working')], []), [['works', 'missing']])
  assert.deepEqual(words([], [seen('beans', 'working')]), [['missing', 'works']])
  // A long command gives the app no event, and the watch sees it run.
  assert.deepEqual(words([heard('beans', 'working', { minutes: 15 })], [seen('beans', 'working', { progressMinutes: 30, runningCommand: { name: 'test' } })]), [['quiet', 'works']])
  assert.deepEqual(words([heard('beans', 'working', { minutes: 14 })], [seen('beans', 'working', { progressMinutes: 15 })]), [['works', 'quiet']])
  assert.deepEqual(words([heard('beans', 'done')], [seen('beans', 'working', { wait: 'claude-login' })]), [['done', 'waits']])
  assert.deepEqual(words([heard('beans', 'working'), heard('beans', 'done')], [seen('beans', 'done'), seen('beans', 'done')]), [['done works', 'done done']])
})

test('what ended, sleeps on another computer or changed in the meantime is no difference', () => {
  const gone = [heard('beans', 'done', { providerSessionOnly: true }), heard('herbs', 'done', { agentEnded: true }), heard('roses', 'working', { connectionId: 'ssh-1' })]
  assert.deepEqual(compare(gone, [seen('seeds', 'done', { live: false }), { workspace: '/garden/shed', retired: true }]).compared, {})
  assert.deepEqual(compare([heard('beans', 'done'), heard('beans', 'working')], [seen('beans', 'done', { live: false }), seen('beans', 'working')]).differences, [])
  assert.deepEqual(compare([heard('beans', 'working')], [seen('beans', 'working', { live: false })]).differences, [{ tool: 'claude', folder: '/garden/beans', app: 'works', watch: 'done' }])
  assert.deepEqual(compare([heard('beans', 'working')], [seen('beans', 'done')], [heard('beans', 'done')]), { at: NOW, compared: {}, moved: 1, differences: [] })
})

test('the list gets one line for each look and never grows without end', async (t) => {
  const folder = mkdtempSync(path.join(tmpdir(), 'workers-'))
  t.after(() => rmSync(folder, { recursive: true }))
  const program = path.join(folder, 'ikarus')
  const list = path.join(folder, 'ikarus-workers.jsonl')
  const play = (script) => {
    writeFileSync(program, `#!/bin/sh\n${script}\n`)
    chmodSync(program, 0o700)
  }
  const look = () => lookAtWorkers({ rows: () => [heard('beans', 'waiting')], folder, program, env: () => ({ PATH: '/usr/bin:/bin', ORCA_CLI_BIN_DIR: '/this/app' }) })
  const last = () => JSON.parse(readFileSync(list, 'utf8').trim().split('\n').at(-1))
  await look()
  assert.ok(!existsSync(list), 'without the command there is no watch')
  const reply = JSON.stringify({ ok: true, result: { workers: [seen('beans', 'working', { last: 'private words' })] } })
  play(`[ "$*" = "worker status --json" ] && [ "$ORCA_CLI_BIN_DIR" = /this/app ] && echo '${reply}'`)
  await look()
  assert.deepEqual(last().differences, [{ tool: 'claude', folder: '/garden/beans', app: 'waits', watch: 'works' }])
  assert.ok(!readFileSync(list, 'utf8').includes('private'))
  assert.equal(statSync(list).mode & 0o777, 0o600)
  play('echo private words >&2; exit 3')
  await look()
  assert.equal(last().missed, 'the watch gave no list (3)')
  play('echo "{}"')
  await look()
  assert.equal(last().missed, 'the watch gave no list (another form)')
  writeFileSync(list, 'x'.repeat(1024 * 1024 + 1))
  await look()
  assert.ok(statSync(list).size < 200)
  assert.ok(existsSync(`${list}.old`))
})

test('the look comes soon after the start, then each hour, and ends with the app', (t) => {
  t.mock.method(console, 'warn', () => {})
  t.mock.timers.enable({ apis: ['setTimeout', 'setInterval'] })
  let looks = 0
  const end = watchWorkers({ rows: () => (looks++, []), folder: '/nowhere', program: process.execPath, env: () => { throw new Error('stop here') } })
  const after = (minutes) => (t.mock.timers.tick(minutes * MINUTE), looks)
  assert.deepEqual([after(4), after(1), after(54), after(1), after(60)], [0, 1, 1, 2, 3])
  end()
  assert.equal(after(300), 3)
})
