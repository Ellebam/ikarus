import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

/** One Docker for all tests, because a Mac checks each new program for seconds. It only ends with the code that CODES has for its command. */
const folder = mkdtempSync(join(tmpdir(), 'run-'))
writeFileSync(join(folder, 'docker'), `#!/bin/bash\ncode=\${CODES##*" $1="}\n[ "$code" = "$CODES" ] || exit "\${code%% *}"\n`)
chmodSync(join(folder, 'docker'), 0o755)
const run = (codes, ...args) => runWith({}, codes, ...args)
function runWith(env, codes, ...args) {
  const CODES = Object.entries(codes).map(([command, code]) => ` ${command}=${code}`).join('')
  const { status, stdout } = spawnSync(fileURLToPath(new URL('run.sh', import.meta.url)), ['unit', ...args], { encoding: 'utf8', env: { ...process.env, PATH: `${folder}:${process.env.PATH}`, RESULTS: join(folder, 'results'), GITHUB_STEP_SUMMARY: '', CODES, ...env } })
  return { status, stdout }
}

test('a wrong commit is a wrong option, and no image is built', () => {
  // A range would miss what is not committed.
  for (const commit of ['no-such-commit', '', 'HEAD...HEAD', 'HEAD..HEAD', '--cached', '--']) {
    const { status, stdout } = run({ build: 9 }, `--since=${commit}`)
    assert.deepEqual([status, /BROKEN cannot use --since=/.test(stdout)], [2, true], commit)
  }
})
test('a test file beside --since is refused and not ignored', () => {
  const { status, stdout } = run({ build: 9 }, '--since=HEAD', '--only=ours', 'src/a.test.ts')
  assert.deepEqual([status, /BROKEN .*src\/a\.test\.ts/.test(stdout)], [2, true])
  assert.equal(run({}, '--since=HEAD', '--only=ours').status, 0)
})
test('a time that is no number of minutes is a wrong option, and no image is built', () => {
  for (const MINUTES of ['abc', '0', '-5', '1.5', '08', '35m', '99999999999999999999']) {
    const { status, stdout } = runWith({ MINUTES }, { build: 9 })
    assert.deepEqual([status, /BROKEN cannot use MINUTES=/.test(stdout)], [2, true], MINUTES)
  }
  for (const MINUTES of ['', '1', '150']) assert.equal(runWith({ MINUTES }, {}).status, 0, MINUTES)
})
test('a failed build is a broken run and never a red test', () => {
  assert.equal(run({ build: 1 }).status, 3)
})
test('the end of the tests is the end of the command', () => {
  for (const code of [0, 1, 2, 3]) assert.equal(run({ run: code }).status, code)
})
