// To whom a Mac gives a saved key, read from a list of its keychain: node --test fork/test/locks.test.mjs
// The lines have the form that a Mac writes. All names and numbers in them are made up.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { test } from 'node:test'

const program = join(dirname(dirname(fileURLToPath(import.meta.url))), 'mac/locks.mjs')
const read = (...items) => {
  const { status, stdout, stderr } = spawnSync(process.execPath, [program], { encoding: 'utf8', input: items.join('\n') })
  assert.equal(status, 0, stderr)
  return stdout
}
const item = (service, bound) => `keychain: "/x/login.keychain-db"
version: 512
class: "genp"
attributes:
    0x00000007 <blob>="a label"
    "acct"<blob>="somebody"
    "svce"<blob>="${service}"
access: 2 entries
    entry 0:
        authorizations (6): decrypt derive export_clear export_wrapped mac sign
        don't-require-password
        description: teamid:NOTTHISONE
        applications (1):
            0: /x/One.app (OK)
${bound ? `    entry 1:
        authorizations (1): partition_id
        don't-require-password
        description: ${bound}
        applications: <null>` : ''}`

test('each key is named with the team or the build it is bound to', () => {
  assert.equal(read(item('one Safe Storage', 'teamid:ABCDE12345'), item('two', 'cdhash:00ff')), 'one Safe Storage\tteamid:ABCDE12345\ntwo\tcdhash:00ff\n')
})
test('a key without such a lock is named too and does not take the lock of the next one', () => {
  assert.equal(read(item('open'), item('two', 'cdhash:00ff')), 'open\tnothing\ntwo\tcdhash:00ff\n')
})
test('an empty keychain gives no line', () => {
  assert.equal(read(''), '')
})
