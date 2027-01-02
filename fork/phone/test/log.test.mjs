// The log of connections keeps private fields out. All values here are made up.
import assert from 'node:assert/strict'
import test from 'node:test'
import { release, tree } from './release.mjs'

test('the log hides private fields and keeps the rest', { skip: tree ? false : 'needs IKARUS_TREE' }, async () => {
  const { redactConnectionLogText: hide } = await release('prod')('src/diagnostics/connection-log-redaction.ts')
  const VALUE = 'made+up/VALUE_1='
  const names = ['token', 'deviceToken', 'inviteToken', 'accessToken', 'refreshToken', 'resumeToken', 'newResumeTokenHash', 'exchangeTicket', 'sharedSecret', 'secretKeyB64', 'clientPrivateKey', 'clientNonceB64', 'deviceProofB64', 'password', 'publicKeyB64', 'authCredential']
  for (const name of names) {
    for (const line of [`{"${name}":"${VALUE}","b":1}`, `${name}: '${VALUE}' x`, `${name}=${VALUE}`, `${name}: Bearer ${VALUE}`, `wss://a.b/c?${name}=${VALUE}&d=1`, `{"${name}":"${VALUE}`]) {
      const hidden = hide(line)
      assert.ok(!hidden.includes('made+up') && hidden.includes('[redacted]'), hidden)
    }
  }
  for (const word of ['orca', 'ikarus', 'ikarus-dev', 'ikarus-staging']) {
    for (const link of [`${word}://pair?code=${VALUE}`, `${word}://pair#${VALUE}`, `${word}://pair/?x=1&code=${VALUE}`]) assert.equal(hide(`open ${link} now`), `open ${word}://pair[redacted] now`)
  }
  for (const line of ['closed, code: 1006', 'ws://192.168.1.20:6768 answered after 120 ms', 'keyId: 7', 'token expired', 'attempt=3 state: connected']) assert.equal(hide(line), line)
})
