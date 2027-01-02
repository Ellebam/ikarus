import { PUSH_LIMITS } from '@orca-cloud/push-contract/push-limits'
import { afterEach, beforeEach, expect, it } from 'vitest'
import { createPushHostKeypair } from '../host-auth/host-challenge-answering.test-fixture.js'
import { deriveHostFingerprint } from '../host-auth/host-fingerprint.js'
import { createPushServerHarness, testPushConfig } from '../http/push-server-harness.test-fixture.js'
import { createPushServer } from '../push-server.js'

const MINUTE = 60_000
const PHONE = 'ab'.repeat(32)
const key = (sign: string) => sign.repeat(43)
const seven = { number: 7, key: key('k') }

let harness: Awaited<ReturnType<typeof createPushServerHarness>>
beforeEach(async () => {
  harness = await createPushServerHarness()
})
afterEach(async () => await harness.close())

/** A computer with its own key that knows the phone. */
async function computer(seed: number, phone = PHONE) {
  const keypair = createPushHostKeypair(seed)
  const token = await harness.signIn(keypair)
  const device = { v: 1, deviceId: `phone-of-${seed}`, platform: 'ios', token: phone, apnsEnvironment: 'production' }
  const { registrationId } = (await (await harness.post('/v1/devices', device, token)).json()) as { registrationId: string }
  const list = async (...questions: object[]) => {
    const answer = await harness.post('/v1/questions', { v: 1, registrationIds: [registrationId], questions }, token)
    await harness.flushDeliveries()
    return answer
  }
  return { name: deriveHostFingerprint(keypair.publicKey), token, registrationId, list }
}

const sent = () =>
  harness.apnsRequests.map(({ headers, body }) => ({ headers, body: JSON.parse(body) as { aps: { alert?: object }; orca: Record<string, unknown> } }))
const alerts = () => sent().filter(({ body }) => body.aps.alert)
const takenBack = () => sent().filter(({ body }) => body.orca.kind === 'dismiss')

it('tells the phone once when two computers report one question at the same moment and again', async () => {
  const [one, two] = [await computer(1), await computer(2)]
  const answers = await Promise.all([one.list(seven), two.list(seven), one.list(seven)])
  expect(answers.map(({ status }) => status)).toEqual([200, 200, 200])
  harness.advanceClock(2 * 24 * 60 * MINUTE)
  const again = await computer(2)
  await again.list(seven)
  expect(alerts()).toHaveLength(1)
  expect(alerts()[0]!.body.aps.alert).toEqual({ title: 'A decision is waiting', body: 'Question 7' })
  expect(alerts()[0]!.body.orca).toMatchObject({ notificationId: `ikarus-question:7:${seven.key}`, source: 'plugin' })
})

it('waits for a phone without network until the answer, at most a day', async () => {
  await (await computer(1)).list(seven)
  expect(Number(alerts()[0]!.headers['apns-expiration']) * 1000 - harness.now()).toBe(24 * 60 * MINUTE)
})

it('takes the notice back under the name it was sent with, also when the computer that sent it sleeps', async () => {
  const [one, two] = [await computer(1), await computer(2)]
  await one.list(seven)
  await two.list(seven)
  harness.advanceClock(4 * MINUTE)
  await two.list()
  expect(takenBack()).toHaveLength(1)
  const [alert, back] = [alerts()[0]!.body.orca, takenBack()[0]!.body.orca]
  expect(back).toMatchObject({ hostFingerprint: one.name, notificationId: alert.notificationId, notificationEpoch: alert.notificationEpoch })
  expect(Number(back.notificationSeq)).toBeGreaterThan(Number(alert.notificationSeq))
  await two.list()
  await one.list()
  expect([alerts().length, takenBack().length]).toEqual([1, 1])
})

it('keeps a question that one computer leaves out while another still reports it', async () => {
  const [one, two] = [await computer(1), await computer(2)]
  await one.list(seven)
  await two.list(seven)
  await two.list()
  expect(takenBack()).toEqual([])
  harness.advanceClock(MINUTE)
  await one.list()
  expect(takenBack()).toHaveLength(1)
})

it('keeps two boards apart, also with the same number', async () => {
  const [one, two] = [await computer(1), await computer(2)]
  const other = { number: 7, key: key('o') }
  await one.list(seven)
  await two.list(other)
  expect(alerts()).toHaveLength(2)
  harness.advanceClock(60 * MINUTE)
  await two.list()
  expect(takenBack().map(({ body }) => body.orca.notificationId)).toEqual([`ikarus-question:7:${other.key}`])
})

it('tells a question again when the first send failed for good, and not while it is still trying', async () => {
  const one = await computer(1)
  harness.setApnsResponse({ status: 503, body: '{}' })
  await one.list(seven)
  await one.list(seven)
  expect(alerts()).toHaveLength(1)
  harness.setApnsResponse({ status: 400, body: '{"reason":"BadTopic"}' })
  harness.advanceClock(MINUTE)
  await harness.flushDeliveries()
  expect(alerts()).toHaveLength(2)
  harness.setApnsResponse({ status: 200, body: '' })
  await one.list(seven)
  await one.list(seven)
  expect(alerts()).toHaveLength(3)
  await one.list()
  expect(takenBack()[0]!.body.orca.notificationEpoch).toBe(alerts()[2]!.body.orca.notificationEpoch)
})

it('tells it again when the server was off while the notice waited, with the same text', async () => {
  const one = await computer(1)
  harness.setApnsResponse({ status: 503, body: '{}' })
  await one.list(seven)
  const bodies: string[] = []
  const next = createPushServer(testPushConfig(), harness.database, {
    now: harness.now,
    apnsTransport: async ({ body }) => (bodies.push(body), { status: 200, body: '' })
  })
  harness.advanceClock(MINUTE)
  await next.worker.runDue()
  await next.worker.stop()
  expect(bodies.map((body) => JSON.parse(body).aps.alert)).toEqual([{ title: 'A decision is waiting', body: 'Question 7' }])

  harness.setApnsResponse({ status: 503, body: '{}' })
  const eight = { number: 8, key: key('e') }
  await one.list(seven, eight)
  harness.advanceClock(30 * MINUTE)
  harness.setApnsResponse({ status: 200, body: '' })
  const before = alerts().length
  await one.list(seven, eight)
  expect(alerts().slice(before).map(({ body }) => body.aps.alert)).toEqual([{ title: 'A decision is waiting', body: 'Question 8' }])
})

it('still takes a notice back when the server was off while the take-back waited, and blocks no other question', async () => {
  const one = await computer(1)
  await one.list(seven)
  harness.setApnsResponse({ status: 503, body: '{}' })
  await one.list()
  harness.advanceClock(30 * MINUTE)
  harness.setApnsResponse({ status: 200, body: '' })
  const before = sent().length
  await one.list({ number: 8, key: key('e') })
  const after = sent().slice(before).map(({ body }) => [body.orca.kind, body.orca.notificationId])
  expect(after).toEqual([['dismiss', `ikarus-question:7:${seven.key}`], ['alert', `ikarus-question:8:${key('e')}`]])
})

it('takes a notice back with a later list when the limit of the queue refused it at first', async () => {
  const one = await computer(1)
  await one.list(seven)
  for (let at = 0; at < PUSH_LIMITS.hostEventsPerWindow; at++) {
    await harness.database.query(
      "INSERT INTO push_events(event_id, host_fingerprint, kind, fingerprint, created_at, expires_at) VALUES (?, ?, 'dismiss', 'x', ?, ?)",
      [`other-${at}`, one.name, harness.now(), harness.now() + MINUTE]
    )
  }
  await one.list()
  expect(takenBack()).toEqual([])
  harness.advanceClock(PUSH_LIMITS.eventQuotaWindowMs + MINUTE)
  await one.list()
  await one.list()
  expect(takenBack()).toHaveLength(1)
})

it('takes a notice back with a later list when Apple refused it at first, and then no more', async () => {
  for (const refusal of [{ status: 403, body: '{"reason":"InvalidProviderToken"}' }, { status: 400, body: '{"reason":"BadTopic"}' }]) {
    const question = { number: refusal.status, key: key('r') }
    const one = await computer(1)
    await one.list(question)
    harness.setApnsResponse(refusal)
    await one.list()
    harness.setApnsResponse({ status: 200, body: '' })
    const before = takenBack().length
    await one.list()
    await one.list()
    expect(takenBack().slice(before).map(({ body }) => body.orca.notificationId)).toEqual([`ikarus-question:${refusal.status}:${question.key}`])
  }
})

it('asks Apple no more to take a notice back from a phone that is gone', async () => {
  const one = await computer(1)
  await one.list(seven)
  harness.setApnsResponse({ status: 410, body: '{"reason":"Unregistered"}' })
  for (let at = 0; at < 3; at++) await one.list()
  expect(takenBack()).toHaveLength(1)
  const rows = await harness.database.query("SELECT COUNT(*) AS total FROM push_events WHERE kind = 'dismiss'")
  expect(Number(rows[0]!.total)).toBe(1)
})

it('gives somebody who knows number and key nothing', async () => {
  const one = await computer(1)
  await one.list(seven)
  const body = { v: 1, registrationIds: [one.registrationId], questions: [] }
  expect((await harness.post('/v1/questions', body)).status).toBe(401)
  expect((await harness.post('/v1/questions', body, seven.key)).status).toBe(401)
  // A computer on the list does not reach the phone of another one, nor end a question that one still reports.
  const two = await computer(2, 'cd'.repeat(32))
  const answer = await harness.post('/v1/questions', { ...body, questions: [seven] }, two.token)
  expect(await answer.json()).toEqual({ results: [{ registrationId: one.registrationId, status: 'error' }] })
  await two.list()
  expect([alerts().length, takenBack().length]).toEqual([1, 0])
})

it('lets no computer send words of its own under the name of a question', async () => {
  const one = await computer(1)
  const notification = {
    notificationId: `ikarus-question:7:${seven.key}`,
    notificationEpoch: '00000000-0000-4000-8000-000000000000',
    notificationSeq: 1,
    source: 'plugin',
    agentState: null,
    title: 'Words',
    body: 'of an agent'
  }
  const send = (other: object) => harness.post('/v1/send', { v: 1, registrationIds: [one.registrationId], notification: { ...notification, ...other } }, one.token)
  expect((await send({ notificationId: 'another' })).status).toBe(200)
  expect((await send({})).status).toBe(400)
})

it('refuses a list with words or anything else in it', async () => {
  const one = await computer(1)
  const wrong = [{ ...seven, title: 'Planted words' }, { number: 0, key: seven.key }, { number: 7, key: 'short' }, { number: '7', key: seven.key }]
  for (const question of wrong) expect((await one.list(question)).status).toBe(400)
  expect((await one.list(seven, seven)).status).toBe(400)
  expect(sent()).toEqual([])
})
