import assert from 'node:assert/strict'
import { lstatSync, mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'

/** What the file takes from Orca, so the test needs no installed packages. `world` holds the helpers by their address. */
const PARTS = `data:text/javascript,${encodeURIComponent(`
  import * as files from 'node:fs/promises'
  export const { readdir, readFile, rm } = files
  export const lstat = async (path) => Object.assign(await files.lstat(path), world.owner?.(path))
  export const errorMessage = (error) => error.message
  export const automaticWorkMarkerPathFor = (path) => path.replace('.pid', '.automatic-work-run.json')
  export const legacyRestoreRecordsPathFor = (path) => path + '.restore'
  export const parseDaemonPidOwner = (text) => JSON.parse(text)
  export const inspectDaemonProcessIdentity = async (pid) => world.process?.(pid) ?? 'match'
  export const endpointIsProvenDead = (outcome) => outcome === 'refused' || outcome === 'missing'
  export const probeSocketConnect = async (path) => (world.probes++, path === world.address.socketPath ? world.probe : world.helpers.has(path) ? 'connected' : 'refused')
  export const resolveDaemonUnixSocketPath = (folder, name) => folder + '/' + name
  export const classifyDaemonGeneration = async () => world.generation()
  export const PROTOCOL_VERSION = 77
  export const rebindCanonicalEndpoint = async (client, to) => world.rebind(client.at, to)
  export class DaemonClient {
    constructor(at) { this.at = at }
    async ensureConnectedWithin() {
      this.helper = world.helpers.get(this.at.socketPath)
      if (!this.helper) throw new Error('no answer')
      world.open++
    }
    getDaemonIdentity() { return { pid: this.helper.pid } }
    async request(type) {
      world.asked.push(type)
      return { sessions: this.helper.terminals.map((sessionId) => ({ sessionId, isAlive: !sessionId.startsWith('ended') })) }
    }
    disconnect() { if (this.helper) world.open--; this.helper = undefined }
  }
`)}`
registerHooks({
  resolve: (name, context, next) =>
    context.parentURL?.endsWith('/finish-move.ts') && name !== 'node:path' && name !== 'node:timers/promises' ? { url: PARTS, shortCircuit: true } : next(name, context),
  load: (url, context, next) =>
    url.endsWith('/finish-move.ts') ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) } : next(url, context)
})
const { finishMove } = await import(process.env.FINISH_MOVE ?? '../own/src/main/ikarus/finish-move.ts')

/** A folder with the left helpers, each `{ pid, terminals }`, and how the world answers. */
async function start(context, left, answers = {}) {
  const folder = mkdtempSync(join(tmpdir(), 'ikarus-move-'))
  const sockets = []
  const address = { socketPath: join(folder, 'daemon.sock'), tokenPath: join(folder, 'daemon.token'), pidPath: join(folder, 'daemon.pid') }
  const world = { probe: 'missing', probes: 0, generation: () => 'exited', helpers: new Map(), asked: [], rebinds: [], open: 0, lines: [], folder, address }
  world.rebind = (from, to) => {
    world.rebinds.push(from.pidPath)
    world.helpers.set(to.socketPath, world.helpers.get(from.socketPath))
  }
  for (const [id, helper] of Object.entries(left)) {
    const file = (end) => join(folder, `.ho-${id}.${end}`)
    writeFileSync(file('pid'), JSON.stringify({ pid: helper.pid }))
    writeFileSync(file('tok'), 'key')
    writeFileSync(file('automatic-work-run.json'), '{}')
    await new Promise((done) => sockets.push(createServer().listen(file('sock'), done)))
    world.helpers.set(file('sock'), helper)
  }
  context.after(() => {
    sockets.forEach((one) => one.close())
    rmSync(folder, { recursive: true, force: true })
  })
  context.mock.method(console, 'warn', (line) => world.lines.push(line))
  Object.assign(world, typeof answers === 'function' ? answers(world) : answers)
  globalThis.world = world
  const before = readdirSync(folder).sort()
  await finishMove(folder, address)
  assert.equal(world.open, 0, 'every connection is closed again')
  assert.deepEqual(world.asked.filter((one) => one !== 'listSessions'), [], 'a helper is only asked for its terminals')
  world.changed = world.rebinds.length > 0 || readdirSync(folder).sort().join() !== before.join()
  return world
}
const ONE = { aaaaaaaa: { pid: 11, terminals: ['a', 'b'] } }
const untouched = (world, ...words) => {
  assert.equal(world.changed, false)
  assert.equal(world.lines.length, words.length ? 1 : 0, world.lines.join())
  for (const word of words) assert.match(world.lines[0], word)
}
const linux = { skip: process.platform !== 'linux' }

test('the next start gives the address to the helper with the terminals', linux, async (context) => {
  const world = await start(context, ONE)
  assert.equal(world.rebinds.length, 1)
  assert.equal(world.helpers.get(world.address.socketPath).pid, 11)
  assert.deepEqual(readdirSync(world.folder), [])
  assert.match(world.lines.join(), /^\[daemon\] An update was cut off\. Terminal helper 11 \(\.ho-aaaaaaaa\) goes on with its open terminals \(2\)$/)
})

test('a helper without a terminal stays and hinders nobody', linux, async (context) => {
  untouched(await start(context, { aaaaaaaa: { pid: 11, terminals: [] } }))
  untouched(await start(context, { aaaaaaaa: { pid: 11, terminals: ['ended'] } }))
  const world = await start(context, { ...ONE, bbbbbbbb: { pid: 12, terminals: [] } })
  assert.equal(world.helpers.get(world.address.socketPath).pid, 11)
  assert.ok(lstatSync(join(world.folder, '.ho-bbbbbbbb.pid')))
})

test('a helper at the normal address keeps it, also a slow one', linux, async (context) => {
  for (const probe of ['connected', 'unknown']) {
    untouched(await start(context, ONE, { probe }), /another terminal helper has the address or has not ended yet, so nothing was changed.* 11 \(\.ho-aaaaaaaa\): it has open terminals \(2\)$/)
    untouched(await start(context, { aaaaaaaa: { pid: 11, terminals: [] } }, { probe }))
  }
})

test('a helper that does not listen but still runs is not gone', linux, async (context) => {
  for (const state of ['live', 'unverifiable']) untouched(await start(context, ONE, { generation: () => state }), /nothing was changed/)
})

test('a helper that is just ending gets the time for it', linux, async (context) => {
  let looks = 0
  const world = await start(context, ONE, { generation: () => (++looks < 4 ? 'live' : 'exited') })
  assert.equal(world.rebinds.length, 1)
})

test('without a left helper the start does not even ask', linux, async (context) => {
  assert.equal((await start(context, {})).probes, 0)
})

test('files of another account are not taken', linux, async (context) => {
  for (const end of ['pid', 'tok', 'sock']) {
    untouched(await start(context, ONE, { owner: (path) => path.endsWith(end) && { uid: 1 } }), /\.ho-aaaaaaaa.*: (it runs, but its file is missing or does not name its process|its process or its files are not surely ours)$/)
  }
})

test('a link in the place of a file is not taken', linux, async (context) => {
  for (const end of ['pid', 'tok']) {
    const world = await start(context, ONE, (world) => {
      const file = join(world.folder, `.ho-aaaaaaaa.${end}`)
      const text = readFileSync(file)
      writeFileSync(join(world.folder, 'other'), text)
      rmSync(file)
      symlinkSync('other', file)
      return {}
    })
    untouched(world, /\.ho-aaaaaaaa.*: (it runs, but its file|its process or its files)/)
  }
})

test('the process must be the one of its file', linux, async (context) => {
  untouched(await start(context, ONE, { process: () => 'unknown' }), /11 \(\.ho-aaaaaaaa\): its process or its files are not surely ours/)
  const other = (world) => ({ helpers: new Map([[join(world.folder, '.ho-aaaaaaaa.sock'), { pid: 99, terminals: ['a'] }]]) })
  untouched(await start(context, ONE, other), /another process answers/)
})

const silent = (id) => (world) => (world.helpers.delete(join(world.folder, `.ho-${id}.sock`)), {})
test('files of a helper that is gone are no doubt', linux, async (context) => {
  const dead = (pid) => (pid === 12 ? 'mismatch' : 'match')
  const two = { ...ONE, bbbbbbbb: { pid: 12, terminals: ['c'] } }
  untouched(await start(context, { bbbbbbbb: two.bbbbbbbb }, (world) => ({ ...silent('bbbbbbbb')(world), process: dead })))
  const world = await start(context, two, (world) => ({ ...silent('bbbbbbbb')(world), process: dead }))
  assert.equal(world.helpers.get(world.address.socketPath).pid, 11)
  // After a restart of the computer its number can be the one of another account.
  const other = await start(context, two, (world) => ({ ...silent('bbbbbbbb')(world), process: (pid) => (pid === 12 ? 'unknown' : 'match') }))
  assert.equal(other.helpers.get(other.address.socketPath).pid, 11)
  // An empty file of a dead helper does not block the good one.
  const empty = await start(context, two, (world) => (writeFileSync(join(world.folder, '.ho-bbbbbbbb.pid'), 'null'), silent('bbbbbbbb')(world)))
  assert.equal(empty.helpers.get(empty.address.socketPath).pid, 11)
})

test('a helper that listens is named also when its file is wrong or missing', linux, async (context) => {
  const words = /\.ho-aaaaaaaa: it runs, but its file is missing or does not name its process$/
  untouched(await start(context, ONE, { process: () => 'mismatch' }), words)
  untouched(await start(context, ONE, (world) => (rmSync(join(world.folder, '.ho-aaaaaaaa.pid')), {})), words)
  untouched(await start(context, ONE, (world) => (rmSync(join(world.folder, '.ho-aaaaaaaa.pid')), rmSync(join(world.folder, '.ho-aaaaaaaa.tok')), {})), words)
})

test('a helper that does not answer or refuses the key stays', linux, async (context) => {
  untouched(await start(context, ONE, { helpers: new Map() }), /11 \(\.ho-aaaaaaaa\): it gave no clear answer: no answer/)
})

test('of two helpers with terminals none is taken and both are named', linux, async (context) => {
  untouched(await start(context, { ...ONE, bbbbbbbb: { pid: 12, terminals: ['c'] } }), /not sure which/, /11 \(\.ho-aaaaaaaa\): it has open terminals \(2\)/, /12 \(\.ho-bbbbbbbb\): it has open terminals \(1\)/)
  untouched(await start(context, { ...ONE, bbbbbbbb: { pid: 12, terminals: ['c'] } }, silent('bbbbbbbb')), /11 \S+: it has open terminals \(2\)/, /12 \S+: it gave no clear answer/)
})

test('when the address then lists other terminals nothing more is touched', linux, async (context) => {
  for (const found of [{ pid: 11, terminals: ['a'] }, { pid: 99, terminals: ['a', 'b'] }]) {
    const world = await start(context, ONE, (world) => ({ rebind: (_, to) => world.helpers.set(to.socketPath, found) }))
    untouched(world, /failed again\. .* out of reach: 11 \(\.ho-aaaaaaaa\)\. the normal address does not list the same terminals/)
  }
})

test('a refused last step stops nothing', linux, async (context) => {
  untouched(await start(context, ONE, { rebind: () => { throw new Error('refused') } }), /refused$/)
})
