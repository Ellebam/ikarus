// What the last job of the Mac app deletes and what it keeps: node --test fork/test/clean-up.test.mjs
// The job runs no code but its own lines, so the lines are read from the workflow. A stand-in answers for GitHub.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'

const workflows = join(dirname(dirname(dirname(fileURLToPath(import.meta.url)))), '.github/workflows')
const text = readFileSync(join(workflows, 'fork-mac.yml'), 'utf8')
const job = text.slice(text.indexOf('\n  clean-up:\n'))
const script = job.slice(job.indexOf('        run: |\n') + '        run: |\n'.length).split('\n').map((line) => line.slice(10)).join('\n')

const ago = (hours) => new Date(Date.now() - hours * 3600000).toISOString().replace('Z', '123456Z')
const box = (id, key, { ref = 'refs/pull/7/merge', hours = 1 } = {}) => ({ id, key, ref, created_at: ago(hours) })
const own = [box(1, 'fork-common-500-1'), box(2, 'fork-app-500-1'), box(3, 'fork-signed-500-1')]
const second = [box(4, 'fork-common-500-2'), box(5, 'fork-app-500-2')]

/** Runs the lines against these caches and returns the ids that are left. */
function left(caches, { results = 'success success', sign = '', broken = false, runs = {} } = {}) {
  const root = mkdtempSync(join(tmpdir(), 'ikarus-clean-up-'))
  after(() => rmSync(root, { recursive: true }))
  const held = join(root, 'held.json')
  writeFileSync(held, JSON.stringify({ actions_caches: caches }))
  writeFileSync(join(root, 'gh'), `#!${process.execPath}
const fs = require('fs')
const args = process.argv.slice(2)
const held = JSON.parse(fs.readFileSync(${JSON.stringify(held)}, 'utf8'))
const run = args[1].split('/actions/runs/')[1]
if (run) {
  const status = ${JSON.stringify(runs)}[run] ?? 'completed'
  if (status.startsWith('HTTP')) { console.error('gh: no answer (' + status + ')'); process.exit(1) }
  console.log(status)
} else if (args.includes('DELETE')) {
  if (${broken}) process.exit(1)
  held.actions_caches = held.actions_caches.filter((one) => one.id !== Number(args.at(-1).split('/').pop()))
  fs.writeFileSync(${JSON.stringify(held)}, JSON.stringify(held))
} else console.log(JSON.stringify(held))
`, { mode: 0o755 })
  // As GitHub starts a step, without the start files of a person.
  const { status, stderr } = spawnSync('bash', ['--noprofile', '--norc', '-e', '-c', script.replace(/\bsleep \d+/, 'sleep 0')], { encoding: 'utf8', env: { PATH: `${root}:${process.env.PATH}`, GITHUB_REPOSITORY: 'a/b', GITHUB_RUN_ID: '500', GITHUB_REF: 'refs/pull/7/merge', RESULTS: results, SIGN: sign } })
  return { status, stderr, ids: JSON.parse(readFileSync(held, 'utf8')).actions_caches.map((one) => one.id) }
}

test('a green run leaves nothing', () => {
  assert.deepEqual(left(own), { status: 0, stderr: '', ids: [] })
  assert.deepEqual(left([...own, ...second]).ids, [], 'also not of an earlier try')
})
test('after a job that failed or was dropped the builds stay until a repeat is green, and the one Mac of a pull request counts too', () => {
  assert.deepEqual(left(own, { results: 'success failure skipped' }).ids, [1, 2, 3])
  assert.deepEqual(left(own, { results: 'success cancelled skipped' }).ids, [1, 2, 3])
  // GitHub had no Mac for 15 minutes, and this is the word it gave then.
  assert.deepEqual(left(own, { results: 'success abandoned skipped' }).ids, [1, 2, 3])
  // A repeat keeps the number of its run. The lines do not ask for the number of the try, so the second and the third one behave alike.
  assert.doesNotMatch(job, /run_attempt|ATTEMPT/)
  assert.match(job, /needs: \[.*\bone-mac\b.*\]/)
})
test('a run with the real key keeps nothing, also after a fault', () => {
  assert.deepEqual(left(own, { results: 'success failure', sign: 'real' }).ids, [])
})
test('the next run of the same branch deletes the older builds, and every run the ones of more than a day', () => {
  const others = [box(11, 'fork-app-400-1'), box(12, 'fork-app-600-1'), box(13, 'fork-app-400-1', { ref: 'refs/pull/8/merge' }), box(14, 'fork-app-300-1', { ref: 'refs/pull/8/merge', hours: 25 })]
  assert.deepEqual(left([...own, ...others], { results: 'failure' }).ids, [1, 2, 3, 12, 13])
  assert.deepEqual(left([...own, ...others]).ids, [12, 13])
})
test('a run that is not over keeps its builds, whatever its age or branch', () => {
  // A start by hand on main waits for the yes of a person while a merge to main runs.
  const waiting = [box(31, 'fork-app-400-1'), box(32, 'fork-signed-400-1', { hours: 30 }), box(33, 'fork-app-300-1', { ref: 'refs/heads/b', hours: 99 })]
  for (const status of ['waiting', 'queued', 'in_progress', 'pending', 'requested']) assert.deepEqual(left([...own, ...waiting], { runs: { 300: status, 400: status } }), { status: 0, stderr: '', ids: [31, 32, 33] }, status)
  assert.deepEqual(left([...own, ...waiting], { runs: { 300: 'waiting' } }).ids, [33])
})
test('a run that GitHub no longer knows is over, and one without an answer counts as not over', () => {
  // What is sure goes all the same, above all what the real key signed.
  for (const status of ['HTTP 502', '', 'no word']) assert.deepEqual(left([...own, box(31, 'fork-app-400-1'), box(32, 'fork-app-300-1')], { runs: { 300: 'HTTP 404', 400: status }, sign: 'real' }), { status: 0, stderr: '', ids: [31] }, status)
})
test('a cache of another workflow is never touched', () => {
  const foreign = [box(21, 'fork-other-400-1', { hours: 99 }), box(22, 'fork-app-400-1-linux', { hours: 99 }), box(23, 'v0-rust-fork-app-400-1', { hours: 99 })]
  assert.deepEqual(left(foreign).ids, [21, 22, 23])
})
test('a build that cannot be deleted makes the job red', () => {
  assert.notEqual(left(own, { broken: true }).status, 0)
})
