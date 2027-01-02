// Two computers, a board with planted words, our server for notices and a stand-in for Apple: IKARUS_TREE=<as computer.test.mjs says> node --test fork/notices/questions.test.mjs
import assert from 'node:assert/strict'
import { generateKeyPairSync } from 'node:crypto'
import { once } from 'node:events'
import fs from 'node:fs'
import http from 'node:http'
import { tmpdir } from 'node:os'
import path from 'node:path'
import test, { mock } from 'node:test'
import { at, calls, computer } from './computer.fixture.mjs'

const { createPushServer } = await import(at('cloud/apps/push/dist/push-server.js'))
const { openInMemoryPushDatabase } = await import(at('cloud/apps/push/dist/database/push-database.js'))
const { BRAND } = await import(at('src/shared/ikarus/brand.ts'))
const { registerBoardCalls } = await import(at('src/main/ikarus/board-calls.ts'))

const PHONE = { deviceId: 'phone', platform: 'ios', token: 'ab'.repeat(32), apnsEnvironment: 'production', filter: {} }
const TOKEN = 'AAECAwQFBgcICQoLDA0ODxAREhMUFRYX'
// Written out, because every program that makes this key has to get the same one.
const KEY = 'hii8fgND34dZMo38WAOwaI-EBniKPXekyAWtmA9osY4'
const wait = (ms) => new Promise((done) => setTimeout(done, ms))
const listen = async (server) => (await once(server.listen(0, '127.0.0.1'), 'listening'), server.address().port)
mock.timers.enable({ apis: ['setInterval'] })

/** A board that answers what `say` holds, and a computer that looks there. */
async function world(t, { app = true } = {}) {
  const room = fs.mkdtempSync(path.join(tmpdir(), 'notices-'))
  const ends = []
  t.after(async () => {
    for (const end of ends.reverse()) await end()
    fs.rmSync(room, { recursive: true })
  })
  const apple = []
  let answer = { status: 200, body: '' }
  const { privateKey } = generateKeyPairSync('ec', { namedCurve: 'P-256', privateKeyEncoding: { type: 'pkcs8', format: 'pem' }, publicKeyEncoding: { type: 'spki', format: 'pem' } })
  const spare = http.createServer()
  const port = await listen(spare)
  await new Promise((done) => spare.close(done))
  const address = `http://127.0.0.1:${port}`
  const database = await openInMemoryPushDatabase()
  const config = { mode: 'active', port, publicUrl: address, dataDir: room, databasePoolMax: 10, apns: { keyPem: privateKey, keyId: 'ABCDE12345', teamId: 'TEAM123456' }, apnsTopic: 'ae.ikarus.mobile', computers: { has: () => true }, trustedProxyHops: 0 }
  const made = createPushServer(config, database, { apnsTransport: async ({ body }) => (apple.push(JSON.parse(body)), answer) })
  await once(made.server.listen(port, '127.0.0.1'), 'listening')
  ends.push(async () => {
    await new Promise((done) => (made.server.close(done), made.server.closeAllConnections()))
    await made.worker.stop()
    await database.close()
  })
  const board = { say: { status: 200, body: { questions: [] } } }
  const boards = http.createServer((_, reply) => reply.writeHead(board.say.status, { 'content-type': 'application/json' }).end(JSON.stringify(board.say.body)))
  const boardAddress = `http://127.0.0.1:${await listen(boards)}`
  ends.push(() => new Promise((done) => (boards.close(done), boards.closeAllConnections())))
  const folder = path.join(room, BRAND.folders.user.replace('~/', ''))
  fs.mkdirSync(folder, { recursive: true })
  fs.writeFileSync(path.join(folder, 'board.json'), JSON.stringify({ address: boardAddress }))
  if (app) {
    // As the app does at its start, for both computers, because they look at one board.
    const before = process.env.HOME
    process.env.HOME = room
    registerBoardCalls()
    process.env.HOME = before
  }
  const start = async (seed, { phone = true } = {}) => {
    const one = computer(seed, address)
    one.service.start()
    ends.push(() => one.service.stop())
    if (phone) assert.equal((await one.registrar.register(PHONE)).registered, true)
    return one
  }
  /** Half a minute goes by on each computer. */
  const pass = async () => {
    mock.timers.tick(30_000)
    await wait(150)
    await made.worker.runDue()
  }
  calls.length = 0
  return { apple, board, start, pass, answerWith: (next) => (answer = next) }
}
const waits = (number, token = TOKEN) => ({ number, token, title: 'Planted title', context: 'Planted words', options: ['Planted choice'], asker: 'Planted asker' })
const open = (...questions) => ({ status: 200, body: { questions } })
const alerts = (apple) => apple.filter((one) => one.aps.alert)
const takenBack = (apple) => apple.filter((one) => one.orca.kind === 'dismiss')

// First in this file, because nobody has handed a board in yet.
test('a sender that got no board, as on the Linux server, sends no list', async (t) => {
  const { apple, board, start, pass } = await world(t, { app: false })
  await start(9)
  const before = calls.length
  board.say = open(waits(7))
  await pass()
  assert.deepEqual([calls.length - before, apple], [0, []])
})

test('two computers give one notice for one question, and no word of it leaves', async (t) => {
  const { apple, board, start, pass } = await world(t)
  await start(1)
  await start(2)
  board.say = open(waits(7))
  await pass()
  await pass()
  assert.deepEqual(alerts(apple).map((one) => one.aps.alert), [{ title: 'A decision is waiting', body: 'Question 7' }])
  assert.equal(alerts(apple)[0].orca.notificationId, `ikarus-question:7:${KEY}`)
  const lists = calls.filter((call) => call.url.endsWith('/v1/questions')).map((call) => JSON.parse(call.body))
  assert.ok(lists.length >= 4)
  for (const list of lists.slice(-4)) assert.deepEqual(list.questions, [{ number: 7, key: KEY }])
  const sent = JSON.stringify([calls, apple])
  assert.ok(!/planted/i.test(sent) && !sent.includes(TOKEN), 'words or the token of the question left')
  board.say = open()
  await pass()
  await pass()
  assert.deepEqual([alerts(apple).length, takenBack(apple).length], [1, 1])
})

test('a board that cannot be read is no empty list', async (t) => {
  const { apple, board, start, pass } = await world(t)
  await start(3)
  board.say = open(waits(7))
  await pass()
  const before = calls.length
  for (const say of [{ status: 500, body: {} }, { status: 403, body: {} }, { status: 200, body: {} }, { status: 200, body: { questions: [{ number: 7 }] } }]) {
    board.say = say
    await pass()
  }
  assert.equal(calls.length, before, 'something was sent')
  assert.deepEqual([alerts(apple).length, takenBack(apple).length], [1, 0])
})

test('without a phone nothing is sent, and a phone that is gone is forgotten', async (t) => {
  const { board, start, pass, answerWith } = await world(t)
  board.say = open(waits(7))
  await start(4, { phone: false })
  await pass()
  assert.deepEqual(calls, [])
  const five = await start(5)
  answerWith({ status: 410, body: '{"reason":"Unregistered"}' })
  await pass()
  await pass()
  assert.equal(five.registry.getDevice('phone').pushRegistration, undefined)
})

test('after its end a sender looks no more', async (t) => {
  const { board, start, pass } = await world(t)
  const six = await start(6)
  six.service.stop()
  calls.length = 0
  board.say = open(waits(7))
  await pass()
  assert.deepEqual(calls, [])
})
