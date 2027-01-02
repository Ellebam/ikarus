// What a computer sends to our server for notices: IKARUS_TREE=<changed release with the packages and the build of cloud/apps/push> node --test fork/notices/computer.test.mjs
import assert from 'node:assert/strict'
import { once } from 'node:events'
import http from 'node:http'
import test from 'node:test'
import { calls, computer, resolvePushGatewayOrigin } from './computer.fixture.mjs'

const wait = (ms) => new Promise((done) => setTimeout(done, ms))
const PHONE = { deviceId: 'phone', platform: 'ios', token: 'ab'.repeat(32), apnsEnvironment: 'production', filter: {} }

test('without an address of ours there is no sender, and nothing leaves', async () => {
  const address = resolvePushGatewayOrigin({ ORCA_PUSH_GATEWAY_URL: 'https://push.set-by-user.net' }, true)
  assert.equal(address, '')
  assert.equal(computer(1, address).service, null)
  await wait(50)
  assert.deepEqual(calls, [])
})

test('what an agent writes does not leave, also with an address', async (t) => {
  const server = http.createServer((_, reply) => reply.writeHead(503).end()).listen(0, '127.0.0.1')
  await once(server, 'listening')
  t.after(() => server.close())
  const one = computer(1, `http://127.0.0.1:${server.address().port}`)
  one.registry.setPushRegistration('phone', { registrationId: 'known', filter: {}, expiresAt: Date.now() + 60_000 })
  one.service.start()
  t.after(() => one.service.stop())
  const identity = { notificationId: 'agent-1', notificationEpoch: 'epoch', notificationSeq: 1 }
  one.tell({ type: 'notification', source: 'agent-task-complete', title: 'Planted words', body: 'Planted words', ...identity, emittedAt: Date.now() })
  one.tell({ type: 'dismiss', ...identity })
  await wait(100)
  assert.deepEqual(calls, [])
})
