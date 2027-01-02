// What the log of a build says after a fault: node --test fork/test/steps.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { test } from 'node:test'

const steps = join(dirname(dirname(fileURLToPath(import.meta.url))), 'steps.sh')

test('a failed step names each place, in both ways that the tools write it, and keeps the rest out of the log', () => {
  const lines = [
    "src/main/a.ts(295,84): error TS2339: Property 'secret' does not exist on type 'never'.",
    "src/renderer/b.tsx:12:5 - error TS2551: Property 'secret' does not exist.",
    'mobile/app/h/[id]/c.tsx(4,1): error TS1005: secret expected.'
  ]
  const script = '. "$1"; step types node -e "console.log(process.argv[1]); process.exit(3)" "$2"'
  const run = spawnSync('bash', ['-c', script, 'x', steps, lines.join('\n')], { encoding: 'utf8' })
  assert.equal(run.status, 3, run.stderr)
  for (const place of ['src/main/a.ts(295,84)', 'src/renderer/b.tsx:12:5', 'mobile/app/h/[id]/c.tsx(4,1)', 'error TS2339']) assert.ok(run.stdout.includes(place), `${place} is missing in\n${run.stdout}`)
  assert.ok(!run.stdout.includes('secret'), run.stdout)
})
test('the two programs that look at names and pictures say in the log what is open, and it starts no command of GitHub', () => {
  const message = ['2 places are undecided', 'src/a.ts:12: a new word', '::stop-commands::x', ...Array.from({ length: 50 }, (_, i) => `line ${i} ${'x'.repeat(400)}`)].join('\n')
  for (const name of ['names', 'pictures']) {
    const { status, stdout } = spawnSync('bash', ['-c', '. "$1"; step "$3" node -e "console.error(process.argv[1]); process.exit(1)" "$2"', 'x', steps, message, name], { encoding: 'utf8' })
    assert.equal(status, 1)
    for (const said of ['2 places are undecided', 'src/a.ts:12: a new word']) assert.ok(stdout.includes(said), stdout)
    assert.ok(!/^\s*::/m.test(stdout), stdout)
    assert.ok(stdout.split('\n').length < 25 && stdout.split('\n').every((line) => line.length < 310), 'the message stays short')
  }
})
