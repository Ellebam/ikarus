// What the Mac asks a person for an app, read from its own record: node --test fork/test/asked.test.mjs
// The lines have the form that a Mac writes. All names and numbers in them are made up.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { test } from 'node:test'

const program = join(dirname(dirname(fileURLToPath(import.meta.url))), 'mac/asked.mjs')
const read = (lines) => {
  const { status, stdout, stderr } = spawnSync(process.execPath, [program, 'test.ours'], { encoding: 'utf8', input: lines.join('\n') })
  assert.equal(status, 0, stderr)
  return stdout.trim().split('\n')
}
const line = (text) => `2027-01-01 20:18:29.368 Df tccd[397:73ed9ad] [com.example:access] ${text}`
const question = (message, id, right, { preflight = 'no', answer = 2, prompt = false } = {}) => [
  line(`AUTHREQ_ATTRIBUTION: msgID=${message}, attribution={responsible={TCCDProcess: identifier=${id}, pid=7, auid=501, euid=501, binary_path=/x}, },`),
  line(`AUTHREQ_CTX: msgID=${message}, function=<private>, service=${right}, preflight=${preflight}, query=1, client_dict=(null), daemon_dict=<private>`),
  ...(prompt ? [line(`AUTHREQ_PROMPTING: msgID=${message}, service=${right}, subject=Sub:{${id}}Resp:{x},`)] : []),
  line(`AUTHREQ_RESULT: msgID=${message}, authValue=${answer}, authReason=5, authVersion=1, desired_auth=0, error=(null),`)
]

test('a question to a person is named with its right, and a look without a question is no question', () => {
  assert.deepEqual(read([
    ...question('4.1', 'test.ours', 'kTCCServiceSystemPolicyDocumentsFolder', { prompt: true, answer: 0 }),
    ...question('4.2', 'test.ours', 'kTCCServiceDeveloperTool', { preflight: 'yes', answer: 0 }),
    ...question('4.3', 'test.ours', 'kTCCServiceDeveloperTool', { preflight: 'yes', answer: 0 })
  ]), [
    'the system asks a person for SystemPolicyDocumentsFolder (1 times)',
    'the system only looks at DeveloperTool and finds no (2 times)'
  ])
})
test('an answer without a window is named as one', () => {
  assert.deepEqual(read(question('4.1', 'test.ours', 'kTCCServiceCamera')), ['the system answers by itself for Camera with yes (1 times)'])
})
test('the questions of another app do not count, and the log says that there were some', () => {
  assert.deepEqual(read(question('4.1', 'test.other', 'kTCCServiceCamera', { prompt: true })), ['the system asks nothing for our app, its record holds 1 questions of others'])
})
test('an empty record proves nothing and says so', () => {
  assert.deepEqual(read(['Timestamp Ty Process[PID:TID]']), ['the record of the Mac holds no question at all, so it says nothing about our app'])
})
