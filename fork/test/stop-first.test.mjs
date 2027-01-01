import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test, { after } from 'node:test'
import { stopAgentFirst, stopFirst } from '../own/src/main/ikarus/stop-first.ts'

const dir = mkdtempSync(join(tmpdir(), 'ikarus-stop-first-'))
after(() => rmSync(dir, { recursive: true }))
const score = (text) => {
  const file = join(dir, text)
  writeFileSync(file, `${text}\n`)
  return file
}

test('a program gets the higher number and keeps one that is higher already', () => {
  assert.deepEqual(stopFirst(score('200'), process.execPath), [process.execPath, '-n', '900', '--'])
  assert.deepEqual(stopFirst(score('950'), process.execPath), [process.execPath, '-n', '950', '--'])
})

test('a computer without the tool or the number still gets its terminal', () => {
  assert.deepEqual(stopFirst(score('0'), join(dir, 'missing')), [])
  assert.deepEqual(stopFirst(join(dir, 'missing'), process.execPath), [])
})

test('the program keeps every entry of its environment', { skip: !existsSync('/usr/bin/choom') }, () => {
  const env = { PATH: '/usr/bin:/bin', 'a.b': '1', 'BASH_FUNC_f%%': '() {  echo hi\n}' }
  const [tool, ...words] = stopFirst()
  const run = (file, args) => execFileSync(file, args, { env, encoding: 'utf8' })
  assert.equal(run(tool, [...words, '/usr/bin/env']), run('/usr/bin/env', []))
  assert.equal(run(tool, [...words, '/bin/cat', '/proc/self/oom_score_adj']).trim(), '900')
})

test('an agent of the server starts behind the same words and keeps everything else', () => {
  const spec = { program: 'claude', args: ['-p', 'a b'], cwd: '/x' }
  assert.deepEqual(stopAgentFirst(spec, ['/usr/bin/choom', '-n', '900', '--']), { program: '/usr/bin/choom', args: ['-n', '900', '--', 'claude', '-p', 'a b'], cwd: '/x' })
  assert.equal(stopAgentFirst(spec, []), spec)
})
