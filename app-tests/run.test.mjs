import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

/** Runs run.sh with a Docker that only ends with this code for each of its commands. */
function run(codes, ...args) {
  const folder = mkdtempSync(join(tmpdir(), 'run-'))
  writeFileSync(join(folder, 'docker'), `#!/bin/bash\ncase $1 in ${Object.entries(codes).map(([command, code]) => `${command}) exit ${code};;`).join(' ')} esac\n`)
  chmodSync(join(folder, 'docker'), 0o755)
  const { status, stdout } = spawnSync(fileURLToPath(new URL('run.sh', import.meta.url)), ['unit', ...args], { encoding: 'utf8', env: { ...process.env, PATH: `${folder}:${process.env.PATH}`, RESULTS: join(folder, 'results'), GITHUB_STEP_SUMMARY: '' } })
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
test('a failed build is a broken run and never a red test', () => {
  assert.equal(run({ build: 1 }).status, 3)
})
test('the end of the tests is the end of the command', () => {
  for (const code of [0, 1, 2, 3]) assert.equal(run({ run: code }).status, code)
})
