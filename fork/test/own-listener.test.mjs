import assert from 'node:assert/strict'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import { readFileSync } from 'node:fs'
import { createServer } from 'node:net'
import path from 'node:path'
import test from 'node:test'
import { pathToFileURL } from 'node:url'

// The file stands in the source of Orca and uses its list of private addresses, whose name has no ending.
const source = (name) => (/^\.\.?\/[\w./-]*[\w-]$/.test(name) && !/\.(ts|mjs|js)$/.test(name) ? `${name}.ts` : name)
/** What the start of Orca takes from its other files, so the test needs no installed packages. */
const PARTS_OF_THE_START = `data:text/javascript,${encodeURIComponent(`
  export const daemonSocketDirIsTrusted = () => false
  export const ensureDaemonSocketDir = () => {}
  export const loadHostDescriptor = async () => ({})
  export const isBrowserEngineSidecarLaunch = () => false
  export class PinnedPortUnavailableError extends Error {}
  export const createRuntimeTransportMetadata = () => ({ kind: 'named-pipe', endpoint: 'local' })
  export const runtimeSocketDirs = () => []
  export const sweepOrphanedRuntimeSockets = () => {}
  export const startRuntimeSocketTransport = async () => ({ transport: { stop: async () => {} }, endpoint: 'local' })
`)}`
registerHooks({
  resolve: (name, context, next) => {
    if (!context.parentURL?.endsWith('.ts')) return next(name, context)
    if (context.parentURL.endsWith('/runtime-rpc-lifecycle.ts') && name.startsWith('.') && !name.endsWith('/own-listener')) return next(PARTS_OF_THE_START, context)
    return next(source(name), context)
  },
  load: (url, context, next) =>
    url.endsWith('.ts')
      ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) }
      : next(url, context)
})
const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const { assertOwnPlace, listenLater, ownBindHost, stopListeningLater, whyNotListening } = await import(
  pathToFileURL(path.join(tree, 'src/main/ikarus/own-listener.ts')).href
)
const taken = () => Object.assign(new Error('x'), { code: 'EADDRINUSE' })

/** The parts of the app that the new try uses, and what it did with them. */
function app({ start = async () => ({ transport: 'socket', endpoint: 'ws://x' }), write = () => {} } = {}) {
  const lists = { active: [], published: [] }
  const seen = { starts: 0, lists, lines: [] }
  const host = {
    listener: { bindHost: () => '127.0.0.1', start: async (registry) => ((seen.starts += 1), start(registry)) },
    metadata: { write }
  }
  return { host, lists, seen }
}
async function freePort() {
  const server = createServer()
  await new Promise((done) => server.listen(0, '127.0.0.1', done))
  const { port } = server.address()
  await new Promise((done) => server.close(done))
  return port
}
async function begin(context, parts, error = taken()) {
  context.mock.timers.enable({ apis: ['setTimeout'] })
  context.mock.method(console, 'error', (...words) => parts.seen.lines.push(words.join(' ')))
  assertOwnPlace('127.0.0.1', await freePort())
  listenLater(parts.host, 'registry', parts.lists, error)
}

test('an address is taken only when it is one private one of this computer', () => {
  for (const host of ['0.0.0.0', '::', '::0', '0:0:0:0:0:0:0:0', '::ffff:0.0.0.0', '192.0.2.9', '8.8.8.8', '2001:db8::1', 'name.example', '']) {
    assert.throws(() => assertOwnPlace(host, 6868), /is not one private address/, host)
  }
  for (const host of ['100.64.250.250', '10.250.250.250', 'fd00::250']) assert.throws(() => assertOwnPlace(host, 6868), /does not have the address/, host)
  for (const host of ['127.0.0.1', '::1', '127.9.9.9']) assertOwnPlace(host, 6868)
})

test('no port of Orca is taken', () => {
  for (const port of [6768, 6769, 6799, 6800, 6831]) assert.throws(() => assertOwnPlace('127.0.0.1', port), /belongs to Orca/)
  for (const port of [6767, 6832, 6868, 0]) assertOwnPlace('127.0.0.1', port)
})

test('without an address there is still one, so Orca never chooses', () => {
  assert.equal(ownBindHost('10.0.0.1'), '10.0.0.1')
  const none = ownBindHost(undefined)
  assert.ok(none)
  if (none === '0.0.0.1') assert.throws(() => assertOwnPlace(none, 6868), /no address of Tailscale/)
})

test('a new try opens the socket, tells the running app and writes it down', async (context) => {
  let written = 0
  const parts = app({ write: () => (written += 1) })
  await begin(context, parts)
  assert.match(whyNotListening(), /another program uses port/)
  assert.equal(parts.seen.starts, 0, 'not at once')
  context.mock.timers.tick(5000)
  while (!parts.lists.active.length) await new Promise(setImmediate)
  assert.deepEqual(parts.lists, { active: ['socket'], published: [{ kind: 'websocket', endpoint: 'ws://x' }] })
  assert.equal(written, 1)
  assert.equal(whyNotListening(), null)
  context.mock.timers.tick(60000)
  assert.equal(parts.seen.starts, 1)
})

test('a socket that is open stays, also when it cannot be written down', async (context) => {
  const parts = app({ write: () => { throw new Error('disk') } })
  await begin(context, parts)
  context.mock.timers.tick(5000)
  while (parts.seen.lines.length < 3) await new Promise(setImmediate)
  context.mock.timers.tick(60000)
  assert.equal(parts.seen.starts, 1)
  assert.equal(parts.lists.active.length, 1)
})

test('a stop during the wait ends it', async (context) => {
  const parts = app()
  await begin(context, parts)
  await stopListeningLater(parts.host)
  context.mock.timers.tick(60000)
  await new Promise(setImmediate)
  assert.equal(parts.seen.starts, 0)
})

test('a stop during a try waits for its socket, so that one is closed with the others', async (context) => {
  let open
  const parts = app({ start: () => new Promise((done) => (open = done)) })
  await begin(context, parts)
  context.mock.timers.tick(5000)
  while (!open) await new Promise(setImmediate)
  let stopped = false
  const stop = stopListeningLater(parts.host).then(() => (stopped = true))
  await new Promise(setImmediate)
  assert.equal(stopped, false)
  open({ transport: 'late', endpoint: 'ws://late' })
  await stop
  assert.deepEqual(parts.lists.active, ['late'])
})

test('the same cause is said once, and a wrong address is not tried again', async (context) => {
  const parts = app({ start: async () => { throw taken() } })
  await begin(context, parts)
  for (let i = 1; i <= 3; i += 1) {
    context.mock.timers.tick(5000)
    while (parts.seen.starts < i) await new Promise(setImmediate)
    for (let n = 0; n < 5; n += 1) await new Promise(setImmediate)
  }
  assert.equal(parts.seen.lines.length, 1)
  await stopListeningLater(parts.host)
  const wrong = app()
  let error
  try { assertOwnPlace('0.0.0.0', 6868) } catch (found) { error = found }
  listenLater(wrong.host, 'registry', wrong.lists, error)
  context.mock.timers.tick(60000)
  await new Promise(setImmediate)
  assert.equal(wrong.seen.starts, 0)
  assert.doesNotMatch(whyNotListening(), /tries again/)
})

test('a new try that ends with a cause for good is the last one', async (context) => {
  const parts = app()
  await begin(context, parts)
  let asked = 0
  // While we wait the address of the setting becomes one that we never take.
  parts.host.listener.bindHost = () => ((asked += 1), '0.0.0.0')
  for (let i = 0; i < 3; i += 1) {
    context.mock.timers.tick(5000)
    for (let n = 0; n < 5; n += 1) await new Promise(setImmediate)
  }
  assert.doesNotMatch(whyNotListening(), /tries again/)
  assert.equal(asked, 1)
})

test('a start that fails at writing down the address leaves no new try behind', async (context) => {
  const { RuntimeRpcLifecycle } = await import(pathToFileURL(path.join(tree, 'src/main/runtime/rpc/server/runtime-rpc-lifecycle.ts')).href)
  context.mock.timers.enable({ apis: ['setTimeout'] })
  context.mock.method(console, 'error', () => {})
  const port = await freePort()
  let starts = 0
  let released = 0
  const nothing = () => {}
  const host = {
    runtime: { parts: { host: { getRuntimeId: () => 'one' }, bots: { notifyBotShareHostKeyReady: nothing } } },
    transports: { isServing: false, serve: nothing, release: () => (released += 1) },
    identity: { load: () => ({ ok: true, deviceRegistry: 'registry' }), publishDescriptor: nothing },
    listener: {
      bindHost: () => '127.0.0.1',
      rememberStartedPort: nothing,
      start: async () => {
        starts += 1
        assertOwnPlace('127.0.0.1', port)
        if (starts === 1) throw taken()
        return { transport: { stop: async () => {} }, endpoint: 'ws://late' }
      }
    },
    localRequests: { receive: nothing },
    metadata: { write: () => { throw new Error('disk') }, watchOwnership: nothing },
    phoneCredentials: { drain: nothing },
    serverRelay: { queuePhonesChanged: nothing },
    sockets: { dispose: nothing }
  }
  const options = { userDataPath: 'none', pid: process.pid, platform: process.platform, enableWebSocket: true }
  await assert.rejects(new RuntimeRpcLifecycle(options, host).start(), /disk/)
  assert.deepEqual([starts, released], [1, 1])
  context.mock.timers.tick(60000)
  // The new try opens and closes the place once before it starts, so give it the time for that.
  for (let n = 0; n < 200; n += 1) await new Promise(setImmediate)
  assert.equal(starts, 1)
})
