import { afterEach, expect, it } from 'vitest'
import { loadPushConfig } from '../config.js'
import { createPushHostKeypair, hostPublicKeyB64 } from '../host-auth/host-challenge-answering.test-fixture.js'
import { deriveHostFingerprint } from '../host-auth/host-fingerprint.js'
import { createPushServerHarness, FCM_TOKEN, notification, testPushConfig } from '../http/push-server-harness.test-fixture.js'
import { createPushServer } from '../push-server.js'

const url = { ORCA_PUSH_PUBLIC_URL: 'https://push.example.com' }
const listed = createPushHostKeypair(1)
const stranger = createPushHostKeypair(2)
const name = deriveHostFingerprint(listed.publicKey)

let harness: Awaited<ReturnType<typeof createPushServerHarness>> | undefined
afterEach(async () => {
  await harness?.close()
  harness = undefined
})

// The same database behind a server with the list as somebody would set it.
function serverWith(list: string | undefined) {
  const { computers } = loadPushConfig({ ...url, IKARUS_PUSH_COMPUTERS: list })
  const { app } = createPushServer({ ...testPushConfig(), computers }, harness!.database, { now: harness!.now })
  return async (path: string, body: unknown, token?: string) =>
    await app.request(path, {
      method: 'POST',
      headers: { 'content-type': 'application/json', ...(token && { authorization: `Bearer ${token}` }) },
      body: JSON.stringify(body)
    })
}

async function signIn(list: string | undefined, keypair: typeof listed) {
  const challenge = await harness!.issueChallenge(keypair)
  const proofB64 = harness!.answer(challenge, keypair)
  return await serverWith(list)('/v1/host/session', { v: 1, challengeId: challenge.challengeId, proofB64 })
}

it('is set to our app and needs no project at Google', () => {
  const config = loadPushConfig(url)
  expect(config.apnsTopic).toBe('ae.ikarus.mobile')
  expect(config.fcmProjectId).toBeUndefined()
})

it('lets only a computer on the list sign in, and nobody without a list', async () => {
  harness = await createPushServerHarness()
  expect((await signIn(`  ${name}\n`, listed)).status).toBe(200)
  for (const [list, keypair] of [[name, stranger], [undefined, listed], ['', listed], [' , ', listed]] as const) {
    const answer = await signIn(list, keypair)
    expect([list, answer.status]).toEqual([list, 403])
    expect(await answer.json()).toEqual({ error: 'not_listed' })
  }
  const [{ total }] = (await harness.database.query('SELECT COUNT(*) AS total FROM push_sessions')) as [{ total: number }]
  expect(Number(total)).toBe(1)
})

it('refuses each call of a computer that left the list, also in a session that still runs', async () => {
  harness = await createPushServerHarness()
  const token = await harness.signIn(listed)
  const registrationId = await harness.registerAndroid(token)
  const device = { v: 1, deviceId: 'two', platform: 'android', token: FCM_TOKEN }
  const notice = { v: 1, registrationIds: [registrationId], notification: notification() }
  const other = deriveHostFingerprint(stranger.publicKey)
  expect((await serverWith(`${other}, ${name}`)('/v1/devices', device, token)).status).toBe(200)
  expect((await serverWith(other)('/v1/devices', device, token)).status).toBe(403)
  expect((await serverWith(other)('/v1/send', notice, token)).status).toBe(403)
  await harness.flushDeliveries()
  expect(harness.fcmRequests).toEqual([])
})

it('stops at a name that no computer can have, instead of leaving one out in silence', () => {
  for (const wrong of ['too-short', `${name}x`, hostPublicKeyB64(listed), '*']) {
    expect(() => loadPushConfig({ ...url, IKARUS_PUSH_COMPUTERS: `${name} ${wrong}` })).toThrow('IKARUS_PUSH_COMPUTERS')
  }
})
