// The gate inside one program: what it refuses, in each way that Node has to call out, and what goes on.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import test from 'node:test'
import { callIsOff } from '../own/src/shared/ikarus/keep-calls-home.ts'

const OFF = ['*.orca.dev', '*.i.posthog.com', 'github.com/stablyai/*/releases', 'raw.githubusercontent.com/stablyai']
const gate = JSON.stringify(new URL('../own/src/shared/ikarus/keep-calls-home.ts', import.meta.url).href)

/** Runs a program of its own, because the gate changes the functions of the whole program. */
function inside(code, env = {}, ours = {}) {
  const text = `
    import * as all from ${gate}
    import { createRequire, syncBuiltinESMExports } from 'node:module'
    const require = createRequire(import.meta.url)
    // Below the gate: each name that Node really asks for.
    const asked = [], below = require('node:dns'), ask = below.lookup
    below.lookup = (name, ...more) => { if (!/^[\\d.]+$/.test(name)) asked.push(name); return ask(name, ...more) }
    all.keepCallsHome(${JSON.stringify(OFF)}, { require, scope: globalThis, ours: ${JSON.stringify(ours)} })
    syncBuiltinESMExports()
    const http = await import('node:http'), https = await import('node:https'), net = await import('node:net'), tls = await import('node:tls'), dns = await import('node:dns'), http2 = await import('node:http2')
    const refused = (e) => [e, e?.cause].some((one) => one?.code === 'ENOTFOUND' && /Ikarus does not call it/.test(one.message))
    const event = (thing) => new Promise((done) => { thing.on('error', (e) => done(refused(e) ? 'refused' : 'other ' + e.code)); for (const n of ['response', 'connect', 'secureConnect']) thing.on(n, () => done('went out')) })
    const promise = (p) => p.then(() => 'went out', (e) => (refused(e) ? 'refused' : 'other ' + (e.cause?.code ?? e.code ?? e.message)))
    const said = {}
    ${code}
    console.log(JSON.stringify(said)); process.exit(0)`
  const run = spawnSync(process.execPath, ['--disable-warning=ExperimentalWarning', '--input-type=module', '-e', text], { encoding: 'utf8', env: { PATH: process.env.PATH, ...env }, timeout: 20000 })
  assert.equal(run.status, 0, run.stderr)
  return JSON.parse(run.stdout)
}

test('an address is off by the end of its name or the start of its path', () => {
  const off = (url) => callIsOff(OFF, url)
  for (const url of [
    'https://orca.dev/whats-new/nudge.json', 'https://ORCA.dev./x', 'wss://push.orca.dev', 'https://a.b.orca.dev:8443/', 'https://user:pw@orca.dev/', 'https://us.i.posthog.com/batch',
    'https://github.com/stablyai/orca/releases/latest', 'https://github.com/StablyAI/orca-hourly/releases.atom', 'https://github.com//stablyai/orca/releases', 'https://github.com/x/../stablyai/orca/releases',
    'https://github.com/stablyai/orca/%72eleases', 'https://raw.githubusercontent.com/stablyai/orca/main/a.json',
    'https://github.com/stablyai/orca/%72eleases/%ZZ', 'git@github.com:stablyai/orca/releases', 'github.com:stablyai/orca/releases', 'ssh://git@github.com/stablyai/orca/releases', 'git://orca.dev/x.git'
  ]) assert.equal(off(url), true, url)
  for (const url of [
    'https://notorca.dev/', 'https://orca.dev.example.com/', 'https://example.com/?u=https://orca.dev', 'https://mcp.posthog.com/mcp', 'https://github.com/stablyai/orca/pull/1', 'https://github.com/someone/orca/releases',
    'https://raw.githubusercontent.com/stablyaix/a', 'file:///orca.dev/x', 'git@github.com:someone/orca.git', 'C:\\orca.dev\\releases', '--orca.dev', 'not an address', 'http://127.0.0.1:1/orca.dev'
  ]) assert.equal(off(url), false, url)
})

test('each way of Node to call out is closed for an address that is off', () => {
  const said = inside(`
    said.fetch = await promise(fetch('https://orca.dev/a'))
    said.fetchUrl = await promise(fetch(new URL('https://github.com/stablyai/orca/releases')))
    said.fetchRequest = await promise(fetch(new Request('https://orca.dev/a')))
    for (const [name, one] of Object.entries({ http, https })) {
      said[name + 'Request'] = await event(one.request(name + '://orca.dev/a').end())
      said[name + 'Get'] = await event(one.get({ hostname: 'github.com', path: '/stablyai/orca/releases/latest' }))
      said[name + 'Defaults'] = await event(one.request(new URL(name + '://github.com/a'), { path: '/stablyai/orca/releases' }).end())
    }
    said.constructor = await event(new http.ClientRequest({ host: 'github.com', path: '/stablyai/orca/releases' }).end())
    said.proxy = await event(http.request({ host: '127.0.0.1', port: 9, path: 'http://orca.dev/a' }).end())
    said.tunnel = await event(http.request({ host: '127.0.0.1', port: 9, method: 'CONNECT', path: 'orca.dev:443' }).end())
    said.tunnelSmall = await event(http.request({ host: '127.0.0.1', port: 9, method: 'connect', path: 'orca.dev:443' }).end())
    const open = net.createServer(() => {}).listen(0, '127.0.0.1'); await new Promise((d) => open.on('listening', d))
    said.tlsOverSocket = await event(tls.connect({ socket: net.connect(open.address().port, '127.0.0.1'), servername: 'orca.dev' }))
    said.net = await event(net.connect(443, 'orca.dev'))
    said.netOptions = await event(net.createConnection({ port: 443, host: 'push.orca.dev' }))
    said.socket = await event(new net.Socket().connect({ port: 443, host: 'orca.dev' }))
    said.tls = await event(tls.connect(443, 'orca.dev'))
    said.tlsName = await event(tls.connect({ host: '127.0.0.1', port: 9, servername: 'orca.dev' }))
    said.http2 = await event(http2.connect('https://orca.dev'))
    said.lookup = await new Promise((done) => dns.lookup('orca.dev', (e) => done(refused(e) ? 'refused' : 'other')))
    said.lookupPromise = await promise(dns.promises.lookup('orca.dev'))
    for (const to of ['orca.dev/a', 'github.com/stablyai/orca/releases', 'control.invalid/a']) await new Promise((done) => { const ws = new WebSocket('wss://' + to); ws.onerror = done; ws.onopen = done })
    asked.length = asked.indexOf('control.invalid') + 1
    said.asked = asked.join()`)
  // A web socket does not say why it failed, so the names below the gate speak for it.
  assert.equal(said.asked, 'control.invalid')
  delete said.asked
  for (const [way, answer] of Object.entries(said)) assert.equal(answer, 'refused', way)
  assert.equal(Object.keys(said).length, 22)
})

test('other calls go on, with their answers and their own errors', () => {
  const said = inside(`
    const server = http.createServer((q, a) => a.end('hello ' + q.url)).listen(0, '127.0.0.1'); await new Promise((d) => server.on('listening', d))
    const at = 'http://127.0.0.1:' + server.address().port
    said.fetch = await (await fetch(at + '/orca.dev')).text()
    said.request = await new Promise((d) => http.request(at + '/b', { headers: { x: '1' } }, (r) => r.setEncoding('utf8').on('data', d)).end())
    said.get = await new Promise((d) => http.get({ port: server.address().port, host: '127.0.0.1', path: '/c' }, (r) => r.setEncoding('utf8').on('data', d)))
    said.net = await new Promise((d) => net.connect(server.address().port, '127.0.0.1', () => d('connected')))
    said.kind = http.request(at).on('error', () => {}) instanceof http.ClientRequest
    const gone = net.createServer().listen(0, '127.0.0.1'); await new Promise((d) => gone.on('listening', d)); const shut = gone.address().port; await new Promise((d) => gone.close(d))
    said.nobody = await promise(fetch('http://127.0.0.1:' + shut))
    const door = http.createServer().listen(0, '127.0.0.1'); await new Promise((d) => door.on('listening', d))
    said.web = await new Promise((d) => { door.on('upgrade', (q, c) => { c.destroy(); d('asked ' + q.url) }); new WebSocket('ws://127.0.0.1:' + door.address().port + '/d').onerror = () => {} })
    said.local = await new Promise((d) => dns.lookup('127.0.0.1', (e, a) => d(a)))`)
  assert.deepEqual(said, { fetch: 'hello /orca.dev', request: 'hello /b', get: 'hello /c', net: 'connected', kind: true, nobody: 'other ECONNREFUSED', web: 'asked /d', local: '127.0.0.1' })
})

test('a redirect does not lead to an address that is off', () => {
  const said = inside(`
    const server = http.createServer((q, a) => a.writeHead(302, { location: 'https://orca.dev/a' }).end()).listen(0, '127.0.0.1'); await new Promise((d) => server.on('listening', d))
    said.fetch = await promise(fetch('http://127.0.0.1:' + server.address().port))`)
  assert.equal(said.fetch, 'refused')
})

test('a redirect inside an allowed name does not lead to a path that is off', () => {
  const said = inside(`
    const went = []
    const server = http.createServer((q, a) => { went.push(q.url); q.url === '/someone/moved' ? a.writeHead(302, { location: '/stablyai/orca/releases/latest' }).end() : a.end('file') }).listen(0, '127.0.0.1'); await new Promise((d) => server.on('listening', d))
    const at = 'http://github.com:' + server.address().port
    // The name leads to the server above.
    const connect = net.default.Socket.prototype.connect
    net.default.Socket.prototype.connect = function (words, ...more) { const list = Array.isArray(words) ? words : [words]; if (list[0]?.host === 'github.com') list[0].host = '127.0.0.1'; return connect.call(this, words, ...more) }
    said.moved = await promise(fetch(at + '/someone/moved'))
    said.file = await (await fetch(at + '/someone/project/releases/download/v1/app.zip')).text()
    said.went = went`)
  assert.deepEqual(said, { moved: 'refused', file: 'file', went: ['/someone/moved', '/someone/project/releases/download/v1/app.zip'] })
})

test('an address of our build goes through, and beside it the makers stay closed', () => {
  const said = inside(`
    const ours = globalThis[Symbol.for('ikarus.ours')]
    said.ours = ours
    said.goes = all.callIsOff(${JSON.stringify(OFF)}, ours.ORCA_CLOUD_API_URL)
    said.makers = await promise(fetch('https://login.orca.dev/a'))
    try { ours.ORCA_CLOUD_API_URL = 'https://login.set-by-user.net' } catch {}
    said.after = ours.ORCA_CLOUD_API_URL`, { ORCA_CLOUD_API_URL: 'https://login.set-by-user.net' }, { ORCA_CLOUD_API_URL: 'https://login.ikarus-check.net' })
  assert.deepEqual(said, { ours: { ORCA_CLOUD_API_URL: 'https://login.ikarus-check.net' }, goes: false, makers: 'refused', after: 'https://login.ikarus-check.net' })
})

test('a worker that is made from a text has the gate too', () => {
  const said = inside(`
    const { Worker } = await import('node:worker_threads')
    const text = "const t = require('node:worker_threads'); const use = [...'ab']; fetch(t.workerData).then(() => 'went out', (e) => e.cause?.code).then((how) => t.parentPort.postMessage([how, use.length, globalThis[Symbol.for('ikarus.ours')].A]))"
    said.worker = await new Promise((done) => new Worker(text, { eval: true, execArgv: [], workerData: 'https://orca.dev/a' }).on('message', done).on('error', (e) => done(String(e))))
    said.kind = new Worker('', { eval: true, execArgv: [] }) instanceof Worker`, {}, { A: 'https://a.ikarus-check.net' })
  assert.deepEqual(said, { worker: ['ENOTFOUND', 2, 'https://a.ikarus-check.net'], kind: true })
})

test('no variable opens it', () => {
  const env = { ORCA_DEV: '1', NODE_ENV: 'development', ORCA_PUSH_GATEWAY_URL: 'https://push.orca.dev', NO_PROXY: '*', HTTPS_PROXY: 'http://127.0.0.1:9', NODE_USE_ENV_PROXY: '1' }
  assert.equal(inside(`said.fetch = await promise(fetch('https://orca.dev/a'))`, env).fetch, 'refused')
})
