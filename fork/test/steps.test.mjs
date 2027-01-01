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
