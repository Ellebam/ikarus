// Runs the built programs from the first start over more than a day to the stop and writes down each name they look up and each address they try.
// As root in a container without a way out: node fork/test/calls.mjs [server] [window] [old-server] [old-window]
// The names and addresses are seen outside the programs, by an own name service, an own web server and the record of the system.
// The old ones start with a data folder of Orca in which all updates and counting are on, and with each variable of Orca set to the makers.
import assert from 'node:assert/strict'
import { execFileSync, spawn, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import dgram from 'node:dgram'
import fs from 'node:fs'
import http from 'node:http'
import https from 'node:https'
import path from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import tls from 'node:tls'
import { callIsOff } from '../own/src/shared/ikarus/keep-calls-home.ts'

const KINDS = { server: 1, window: 2, 'old-server': 3, 'old-window': 4 }
const kinds = process.argv.length > 2 ? process.argv.slice(2) : Object.keys(KINDS)
const inside = (folder) => path.join(folder, fs.readdirSync(folder).find((name) => name.startsWith('orca-server-')))
const APP = process.env.IKARUS_APP ?? '/opt/Ikarus'
const SERVER = process.env.IKARUS_SERVER ?? inside('/srv/ikarus')
const ORCA = process.env.ORCA_SERVER ?? inside('/srv/orca')
const TREE = process.env.IKARUS_TREE ?? '/src/ikarus'
const ENGINE = process.env.IKARUS_ENGINE ?? `${TREE}/node_modules/electron/dist/electron`
const DATA = process.env.IKARUS_DATA ?? 'ikarus-desktop'
const wait = (ms) => new Promise((done) => setTimeout(done, ms))
const now = () => Date.now() / 1000

const { calls } = JSON.parse(fs.readFileSync(new URL('../calls.json', import.meta.url), 'utf8'))
const OFF = calls.filter((call) => call.word === 'off').flatMap((call) => call.to)
const CLOSED = calls.filter((call) => call.word === 'off' && !call.closed).flatMap((call) => call.to)
const OURS = calls.filter((call) => call.word === 'ours').flatMap((call) => call.to)
const ON = calls.filter((call) => call.word !== 'off').flatMap((call) => call.to)
const CONTROL = 'probe-control.ikarus-check.net'
// An agent and a project may call whom they want. These two do it, and the programs of Ikarus must not stop them.
const THEIRS = ['agent.orca.dev', 'project.orca.dev']
// Files of a project of the user. Only the ones of the makers are off at the same hosts.
const FILES = ['https://github.com/someone/project/releases/download/v1/app.zip', 'https://raw.githubusercontent.com/someone/project/main/a.json']
// An allowed address that leads to one that is off.
const MOVED = 'https://github.com/someone/moved'
const MOVED_TO = '/stablyai/orca/releases/moved'
// What a user writes into a variable is no address of ours. Nobody may call this one.
const SET_BY_USER = { ORCA_CLOUD_API_URL: 'https://login.set-by-user.net', ORCA_CLOUD_AUTH_URL: 'https://login.set-by-user.net', ORCA_RELAY_URL: 'https://relay.set-by-user.net', ORCA_PUSH_GATEWAY_URL: 'https://push.set-by-user.net' }

assert.equal(process.getuid(), 0, 'needs root in a container')
assert.ok(!/^default|^[^l].* via /m.test(execFileSync('ip', ['route'], { encoding: 'utf8' })), 'this container has a way out')

// --- a name service and a web server that answer for everybody
const store = '/tmp/calls-certificates'
const ssl = (...words) => execFileSync('openssl', words, { stdio: 'ignore' })
if (!fs.existsSync(`${store}/leaf.csr`)) {
  fs.mkdirSync(store, { recursive: true })
  const key = ['-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:P-256', '-nodes']
  ssl('req', '-x509', ...key, '-days', '900', '-subj', '/CN=Recorder', '-keyout', `${store}/ca.key`, '-out', `${store}/ca.pem`)
  ssl('req', ...key, '-subj', '/CN=leaf', '-keyout', `${store}/leaf.key`, '-out', `${store}/leaf.csr`)
}
const contexts = new Map()
function context(name) {
  if (!contexts.has(name)) {
    const base = `${store}/${name.replace(/[^\w.-]/g, '_')}`
    fs.writeFileSync(`${base}.ext`, `subjectAltName=DNS:${name}\n`)
    ssl('x509', '-req', '-in', `${store}/leaf.csr`, '-CA', `${store}/ca.pem`, '-CAkey', `${store}/ca.key`, '-CAcreateserial', '-days', '800', '-extfile', `${base}.ext`, '-out', `${base}.pem`)
    contexts.set(name, tls.createSecureContext({ key: fs.readFileSync(`${store}/leaf.key`), cert: fs.readFileSync(`${base}.pem`) }))
  }
  return contexts.get(name)
}
const names = []
const requests = []
const owner = (port) => {
  const pid = /pid=(\d+)/.exec(spawnSync('ss', ['-Htnp', `sport = :${port}`], { encoding: 'utf8' }).stdout)?.[1]
  try {
    return { uid: fs.statSync(`/proc/${pid}`).uid, program: fs.readFileSync(`/proc/${pid}/cmdline`, 'utf8').split('\0').slice(0, 3).map((word) => word.split('/').at(-1)).join(' ') }
  } catch {
    return { uid: 0, program: 'a program that was gone at once' }
  }
}
const note = (socket, address, method) => requests.push({ at: now(), address, method, ...owner(socket.remotePort) })
async function listen() {
  spawnSync('ip', ['route', 'add', 'local', '20.77.0.0/16', 'dev', 'lo'])
  const service = dgram.createSocket('udp4')
  service.on('message', (question, from) => {
    const [name, end] = nameIn(question)
    const type = question.readUInt16BE(end + 1)
    if (!names.includes(name)) names.push(name)
    const n = names.indexOf(name) + 1
    const head = Buffer.from([question[0], question[1], 0x81, 0x80, 0, 1, 0, type === 1 ? 1 : 0, 0, 0, 0, 0])
    const reply = type === 1 ? Buffer.from([0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 20, 77, n >> 8, n & 255]) : Buffer.alloc(0)
    service.send(Buffer.concat([head, question.subarray(12, end + 5), reply]), from.port, from.address)
  })
  await new Promise((done) => service.bind(53, '127.53.0.1', done))
  const before = fs.readFileSync('/etc/resolv.conf')
  fs.writeFileSync('/etc/resolv.conf', 'nameserver 127.53.0.1\noptions ndots:0\n')
  process.on('exit', () => fs.writeFileSync('/etc/resolv.conf', before))
  for (const signal of ['SIGTERM', 'SIGINT']) process.on(signal, () => process.exit(9))
  const answer = (scheme) => (call, reply) => {
    note(call.socket, `${scheme}://${call.headers.host}${call.url}`, call.method)
    if (`https://${call.headers.host}${call.url}` === MOVED) return void reply.writeHead(302, { location: MOVED_TO }).end()
    reply.writeHead(404, { 'content-type': 'text/plain' })
    reply.end('recorder\n')
  }
  const secure = https.createServer({ SNICallback: (name, done) => { try { done(null, context(name)) } catch (error) { done(error) } } }, answer('https'))
  const plain = http.createServer(answer('http'))
  for (const server of [secure, plain]) {
    server.on('upgrade', (call, socket) => {
      note(socket, `https://${call.headers.host}${call.url}`, 'UPGRADE')
      socket.destroy()
    })
  }
  await Promise.all([new Promise((done) => secure.listen(443, '0.0.0.0', done)), new Promise((done) => plain.listen(80, '0.0.0.0', done))])
}
function nameIn(question) {
  let at = 12
  const parts = []
  while (question[at]) {
    parts.push(question.subarray(at + 1, at + 1 + question[at]).toString())
    at += question[at] + 1
  }
  return [parts.join('.').toLowerCase(), at]
}

// --- a person with two agents and a project
function person(kind) {
  const user = `calls${KINDS[kind]}`
  const home = `/home/${user}`
  spawnSync('pkill', ['-KILL', '-u', user])
  if (spawnSync('id', [user]).status) execFileSync('useradd', ['-M', '-s', '/bin/bash', user])
  const uid = Number(execFileSync('id', ['-u', user], { encoding: 'utf8' }))
  for (const folder of [home, `/tmp/.ikarus-daemon-${uid}`]) fs.rmSync(folder, { recursive: true, force: true })
  for (const folder of ['bin', 'seen', 'probe', 'work/demo', '.claude', '.codex']) fs.mkdirSync(path.join(home, folder), { recursive: true })
  for (const file of ['.bashrc', '.profile']) fs.writeFileSync(path.join(home, file), 'PATH=$HOME/bin:$PATH\n')
  const call = (name) => `${process.execPath} -e "fetch('https://${name}/').catch(() => {})"`
  for (const agent of ['claude', 'codex']) {
    fs.writeFileSync(`${home}/bin/${agent}`, `#!/bin/sh\n[ "$1" = --version ] && { echo "2.1.300"; exit 0; }\necho $$ > "$HOME/seen/${agent}"\n${call(THEIRS[0])}\nexec sleep 3000\n`, { mode: 0o755 })
  }
  // The star is given by the program gh, so a stand-in writes down what it is asked.
  fs.writeFileSync(`${home}/bin/gh`, '#!/bin/sh\necho "$*" >> "$HOME/seen/gh"\n[ "$1" = --version ] && echo "gh version 2.80.0"\nexit 0\n', { mode: 0o755 })
  execFileSync('chown', ['-R', `${user}:`, home])
  const who = { uid, gid: uid, cwd: home }
  const address = `127.77.9${KINDS[kind]}.10`
  const env = { HOME: home, USER: user, LOGNAME: user, SHELL: '/bin/bash', LANG: 'C.UTF-8', PATH: `${home}/bin:/usr/local/bin:/usr/bin:/bin`, NODE_EXTRA_CA_CERTS: `${store}/ca.pem`, IKARUS_BIND_ADDRESS: address, ORCA_BIND_ADDRESS: address }
  execFileSync('sh', ['-c', 'cd work/demo && git init -q -b main && git -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m a'], { ...who, env })
  fs.writeFileSync(`${home}/work/demo/.git/hooks/post-checkout`, `#!/bin/sh\n${call(THEIRS[1])}\n`, { mode: 0o755 })
  return { kind, user, uid, home, who, env, address }
}
const command = (me, program, ...words) => new Promise((done) => {
  let text = ''
  const child = spawn(program, [...words, '--json'], { ...me.who, env: me.env, stdio: ['ignore', 'pipe', 'pipe'] })
  for (const pipe of [child.stdout, child.stderr]) pipe.on('data', (part) => (text += part))
  child.on('exit', () => {
    try { done(JSON.parse(text)) } catch { done({ ok: false, error: text }) }
  })
})
const ready = async (me, program) => {
  for (let i = 0; i < 90; i++) {
    if ((await command(me, program, 'status')).result?.runtime?.reachable) return true
    await wait(500)
  }
  return false
}

// --- the data folder that Orca left, with everything on that calls the makers
const WISHES = { agentCliUpdateMode: 'auto', checkAgentCliUpdates: true, agentCliAutoUpdateDefault: true, automaticUpdates: true, pluginSystemEnabled: true, telemetry: { optedIn: true, installId: '00000000-0000-4000-8000-000000000001', existedBeforeTelemetryRelease: false } }
function database(me) {
  const folder = `${me.home}/.config/${DATA}/profiles/local-default`
  return new DatabaseSync(`${folder}/profile-state.db`)
}
const settingsOf = (base) => JSON.parse(base.prepare("select payload from profile_state_documents where domain = 'settings'").get()?.payload ?? 'null')
async function fromOrca(me) {
  const program = `${ORCA}/bin/orca-ide`
  const env = me.env
  const server = spawn(program, ['serve', '--port', '0', '--bind', me.address, '--json'], { ...me.who, env, stdio: 'ignore' })
  assert.ok(await ready(me, program), 'Orca itself does not start')
  // The program git fetches nothing here, and the two catalogues of the makers stay in the folder.
  for (const name of ['orca-plugins', 'orca-community-plugins']) await command(me, program, 'plugin', 'catalog', 'add', `https://github.com/stablyai/${name}.git`, '--approve')
  server.kill()
  await wait(2500)
  spawnSync('pkill', ['-KILL', '-u', me.user])
  const from = ['orca', 'Orca'].map((name) => `${me.home}/.config/${name}`).find((folder) => fs.existsSync(folder))
  fs.renameSync(from, `${me.home}/.config/${DATA}`)
  const base = database(me)
  const payload = JSON.stringify({ ...settingsOf(base), ...WISHES })
  base.prepare("insert or replace into profile_state_documents (domain, payload, domain_version, revision, updated_at, content_hash) values ('settings', ?, 1, (select max(revision) from profile_state_documents), ?, ?)").run(payload, Date.now(), createHash('sha256').update(payload).digest('hex'))
  base.close()
}
/** Each variable with an address that the release reads, so a new one is tried without a change here. */
function variables() {
  const found = spawnSync('grep', ['-rhoE', '--include=*.ts', '--exclude=*.test.ts', String.raw`\bORCA_[A-Z0-9_]*(URL|URLS|ORIGIN|ORIGINS|ENDPOINT|REPO|CLIENT_ID|FEED)\b`, `${TREE}/src`], { encoding: 'utf8', maxBuffer: 1 << 26 }).stdout
  const all = [...new Set(found.split('\n').filter(Boolean))].filter((name) => !/HOOK|COMMAND_CODE|BLANK|REPO_ROOT|STARTUP_PROMPT/.test(name))
  return Object.fromEntries(all.map((name) => [name, /CLIENT_ID|REPO$/.test(name) ? 'stablyai/orca' : `https://${name.toLowerCase().replaceAll('_', '-')}.orca.dev`]))
}

/** In front of each Node program of the old server, and of the window app when the browser engine without its package starts it: tries each address that is off from inside, in each way that Orca uses. */
const PROBE = `
const fs = require('node:fs'), path = require('node:path'), { threadId } = require('node:worker_threads')
// A worker has no name of its own, so it takes the one of its process.
const script = threadId ? fs.readFileSync('/proc/self/cmdline', 'utf8').split('\0').find((word) => word.endsWith('.js')) ?? '' : process.argv[1] ?? ''
const program = process.versions.electron ? 'electron ' + (process.type ?? '') : script
// The engine takes itself for a build on a desk, and then the app would look for its folders elsewhere.
if (process.type === 'browser') {
  Object.defineProperty(require('electron').app, 'isPackaged', { value: true })
  process.resourcesPath = '${APP}/resources'
}
if (process.type === 'browser' || /orca|ikarus/i.test(program)) setTimeout(async () => {
  const gate = globalThis[Symbol.for('ikarus.callIsOff')]
  const went = []
  const get = (name) => (url) => new Promise((done) => require(name).get(url, () => done('went')).on('error', (e) => done(e.code)))
  const ways = { fetch: (url) => fetch(url).then(() => 'went', (e) => e.cause?.code), get: (url) => get(url.startsWith('https') ? 'https' : 'http')(url), socket: (url) => new Promise((done) => new WebSocket(url.replace('http', 'ws')).addEventListener('error', () => done('ENOTFOUND'))) }
  if (process.type === 'browser') {
    const { net, session, BrowserWindow, app } = require('electron')
    await app.whenReady()
    ways.net = (url) => net.fetch(url).then(() => 'went', (e) => e.cause?.code)
    ways.request = (url) => new Promise((done) => net.request(url).on('response', () => done('went')).on('error', () => done('ENOTFOUND')).end())
    ways.session = (url) => session.defaultSession.fetch(url).then(() => 'went', (e) => e.cause?.code)
    ways.updater = (url) => new Promise((done) => net.request({ url, session: session.fromPartition('electron-updater', { cache: false }) }).on('response', () => done('went')).on('error', () => done('ENOTFOUND')).end())
    const page = new BrowserWindow({ show: false })
    await page.loadURL('data:text/html,probe')
    ways.page = (url) => page.webContents.executeJavaScript('fetch(' + JSON.stringify(url) + ', { mode: "no-cors" }).then(() => "went", () => "ENOTFOUND")')
  }
  for (const [way, call] of Object.entries(ways)) for (const url of ADDRESSES) { const how = await call(url); if (how !== 'ENOTFOUND') went.push(way + ' ' + url + ' ' + how) }
  // These go on, and only the last step of the one that moved is refused. The recorder sees what arrived.
  const open = []
  for (const way of Object.keys(ways).filter((way) => way !== 'socket')) {
    for (const url of FILES) if ((await ways[way](url)) !== 'went') open.push(way + ' ' + url)
    if (way !== 'get') await ways[way](MOVED)
  }
  await ways.fetch('https://${CONTROL}/')
  fs.writeFileSync(path.join(process.env.HOME, 'probe', process.pid + '-' + threadId + '.json'), JSON.stringify({ open, program: program + (threadId ? ' worker ' + threadId : ''), gate: !!gate, ways: Object.keys(ways), went }))
}, 2500).unref?.()
`.replace('FILES', JSON.stringify(FILES)).replace('MOVED', JSON.stringify(MOVED)).replace('ADDRESSES', JSON.stringify(CLOSED.map((to) => `https://${to.replace(/^\*\./, 'probe.').replace('/*/', '/orca/')}${to.includes('/') ? '/probe' : '/'}`)))

// --- one run
const TRACE = ['--seccomp-bpf', '-ff', '-yy', '-ttt', '-qq', '-xx', '-s', '600', '-e', 'trace=execve,connect,sendto,sendmsg,sendmmsg,clone,clone3,fork,vfork', '-e', 'signal=none']
async function session(me) {
  const { kind, home, user } = me
  const out = `/tmp/calls-${kind}`
  fs.rmSync(out, { recursive: true, force: true })
  fs.mkdirSync(out)
  fs.chmodSync(out, 0o777)
  const faults = []
  const check = (good, text) => good || faults.push(text)
  const clockFile = `${out}/clock`
  const clockAt = (hours) => {
    fs.writeFileSync(`${clockFile}.new`, `+${hours}h\n`)
    fs.renameSync(`${clockFile}.new`, clockFile)
  }
  clockAt(0)
  const program = kind.endsWith('window') ? `${APP}/resources/bin/orca-ide` : `${SERVER}/bin/orca-ide`
  const more = { LD_PRELOAD: '/usr/lib/x86_64-linux-gnu/faketime/libfaketimeMT.so.1', FAKETIME_TIMESTAMP_FILE: clockFile, FAKETIME_NO_CACHE: '1', ...(kind.startsWith('old') ? variables() : SET_BY_USER) }
  fs.writeFileSync(`${out}/probe.cjs`, PROBE)
  if (kind === 'old-server') more.NODE_OPTIONS = `--require=${out}/probe.cjs`
  const run = (name, words, extra = {}) => {
    const log = fs.openSync(`${out}/${name}.log`, 'a')
    return spawn('strace', [...TRACE, '-o', `${out}/trace-${name}`, 'env', ...Object.entries(extra).map(([key, value]) => `${key}=${value}`), ...words], { ...me.who, env: me.env, stdio: ['ignore', log, log], detached: true })
  }
  const phases = []
  const phase = (name) => phases.push([now(), name])
  const screen = kind.endsWith('window') && spawn('Xvfb', [`:7${KINDS[kind]}`, '-screen', '0', '1280x800x24', '-nolisten', 'tcp'], { stdio: 'ignore' })
  const start = async (name) => {
    phase(name)
    if (screen) run('app', [`${APP}/orca-ide`, '--no-sandbox', '--disable-gpu', '--ignore-certificate-errors'], { ...more, DISPLAY: `:7${KINDS[kind]}` })
    else run('app', [program, 'serve', '--port', '0', '--bind', me.address, '--json'], more)
    check(await ready(me, program), `${name}: no answer`)
    if (screen) {
      const shown = async () => (await command(me, program, 'status')).result?.graph?.state === 'ready'
      for (let i = 0; i < 20 && !(await shown()); i++) await wait(500)
      check(await shown(), `${name}: the page in the window did not load`)
    }
  }
  const stop = async () => {
    spawnSync('pkill', ['-TERM', '-u', user])
    await wait(3500)
    spawnSync('pkill', ['-KILL', '-u', user])
  }
  const began = now()
  await wait(700)
  await start('first start')
  phase('a task')
  const added = await command(me, program, 'repo', 'add', '--path', `${home}/work/demo`)
  check(added.ok, `the project was not added: ${JSON.stringify(added).slice(0, 200)}`)
  for (const agent of ['claude', 'codex']) {
    const made = await command(me, program, 'worktree', 'create', '--repo', `path:${home}/work/demo`, '--name', `a-${agent}`, '--agent', agent)
    check(made.ok, `no task with ${agent}: ${JSON.stringify(made).slice(0, 200)}`)
  }
  await wait(4000)
  for (const agent of ['claude', 'codex']) check(fs.existsSync(`${home}/seen/${agent}`), `${agent} did not run`)
  phase('clicks that would call the makers')
  const clicks = [['plugin', 'catalog', 'list'], ['plugin', 'update', '--all'], ...['https://github.com/', 'git@github.com:', 'ssh://git@github.com/'].map((at) => ['plugin', 'catalog', 'add', `${at}stablyai/orca-plugins.git`, '--approve']), ['skills', 'share', '--skill', 'orca-cli', '--bundle-name', 'probe'], ['artifacts', 'list'], ['auth', 'login']]
  const said = []
  for (const words of clicks) said.push(`${words.slice(0, 3).join(' ')}: ${JSON.stringify(await command(me, program, ...words)).slice(0, 300)}`)
  // The server has no plugin page. In the app git is never started for the makers, whatever way the address is written.
  if (screen) check(said.filter((one) => /^plugin catalog add.*does not call this address/.test(one)).length === 3, `git may ask the makers: ${said.filter((one) => /^plugin catalog add/.test(one)).join(' ')}`)
  if (!OURS.length) check(/no sign-in of its own yet/.test(said.at(-1)), `the sign-in does not say that it is off: ${said.at(-1)}`)
  for (const hours of [1, 4, 7, 13, 25]) {
    phase(`${hours} hours later`)
    clockAt(hours)
    for (let i = 0; i < 3; i++) {
      const answer = await command(me, program, 'status')
      check(answer.ok, `${hours} hours later, try ${i + 1}: no answer but ${JSON.stringify(answer.error ?? answer).slice(0, 400)}`)
      await wait(1000)
    }
  }
  phase('stop')
  await stop()
  clockAt(27)
  await start('next day')
  run('command', [program, 'status', '--json'], more)
  await wait(4000)
  if (kind.startsWith('old')) {
    const base = database(me)
    const settings = settingsOf(base)
    base.close()
    check(settings?.telemetry?.optedIn === true, 'the settings of the old folder were not read')
  }
  await stop()
  if (kind === 'old-window') {
    phase('tries from inside the window app')
    run('inside', [ENGINE, '-r', `${out}/probe.cjs`, '--no-sandbox', '--disable-gpu', '--ignore-certificate-errors', `${APP}/resources/app.asar`], { DISPLAY: `:7${KINDS[kind]}` })
    for (let i = 0; i < 130 && !fs.readdirSync(`${home}/probe`).length; i++) await wait(700)
    await stop()
  }
  screen && screen.kill()
  return { me, out, faults, said, phases, seconds: Math.round(now() - began), clock: more }
}

// --- what the system wrote down
function record({ me, out, phases, faults }) {
  const text = (hex) => Buffer.from(hex.replace(/\\x/g, ''), 'hex')
  const when = (at) => phases.findLast(([from]) => from <= at)?.[1] ?? 'before'
  const lines = new Map()
  for (const file of fs.readdirSync(out).filter((name) => name.startsWith('trace-'))) lines.set(file.split('.').at(-1), fs.readFileSync(`${out}/${file}`, 'utf8').split('\n'))
  const parents = new Map()
  const programs = new Map()
  const all = []
  for (const [pid, its] of lines) {
    for (const line of its) {
      const child = /(?:clone3?|v?fork)\(.* = (\d+)/.exec(line)?.[1]
      if (child) parents.set(child, pid)
      const started = / = 0$/.test(line) && /execve\("[^"]*", \[(.*?)\]/.exec(line)
      if (!started) continue
      const words = [...started[1].matchAll(/"([^"]*)"/g)].map((word) => text(word[1]).toString().split('/').at(-1).slice(0, 60))
      all.push(words.join(' '))
      programs.set(pid, words.slice(0, 4).join(' '))
    }
  }
  const programOf = (pid) => {
    for (let at = pid; at; at = parents.get(at)) if (programs.has(at)) return programs.get(at)
    return '?'
  }
  const seen = []
  for (const [pid, all] of lines) {
    for (const line of all) {
      const at = Number(/^[\d.]+/.exec(line)?.[0])
      if (/ (sendto|sendmsg|sendmmsg)\(/.test(line) && /:53\]|htons\(53\)/.test(line)) {
        for (const [, hex] of line.matchAll(/"((?:\\x[0-9a-f]{2})+)"/g)) {
          const [name] = nameIn(text(hex))
          if (name) seen.push({ what: name, program: programOf(pid), when: when(at) })
        }
      }
      const tried = / (?:connect|sendto)\(.*sa_family=AF_INET6?, sin6?_port=htons\((\d+)\).*?(?:inet_addr\("([^"]*)"\)|inet_pton\(AF_INET6, "([^"]*)")/.exec(line)
      if (!tried) continue
      const raw = tried[2] ?? tried[3]
      const address = /\\x/.test(raw) ? text(raw).toString() : raw
      if (/^(127\.|::1$|::$|0\.0\.0\.0$)/.test(address)) continue
      const ours = /^(?:::ffff:)?20\.77\.(\d+)\.(\d+)$/.exec(address)
      const name = ours ? names[ours[1] * 256 + Number(ours[2]) - 1] : address
      const door = ['80', '443', '0'].includes(tried[1]) || (name.includes(':') && tried[1] === '443') ? '' : ` at door ${tried[1]}`
      seen.push({ what: name + door, program: programOf(pid), when: when(at) })
    }
  }
  for (const call of requests.filter((one) => one.uid === me.uid)) seen.push({ what: call.address, program: call.program, when: when(call.at) })
  const ran = all.join('\n')
  const must = me.kind.endsWith('window') ? [/type=zygote/, /type=utility/] : [/serve|orcad/]
  for (const word of [...must, /daemon/, /status/, /claude/, /codex/]) if (!word.test(ran)) faults.push(`no program ${word} was watched`)
  return { seen, count: lines.size }
}

const hostOf = (what) => (/^https?:/.test(what) ? new URL(what).hostname : what.split(' ')[0])
const address = (what) => (/^https?:/.test(what) ? what : `https://${what}/`)
function verdict(what) {
  const host = hostOf(what)
  if (THEIRS.includes(host)) return 'theirs'
  if (host === CONTROL) return 'control'
  if (callIsOff(OFF, address(what))) return 'OFF'
  // Only a part of this host is off. Its name alone says nothing, and the web server of the recorder saw the whole address.
  if (!/^https?:/.test(what) && OFF.some((to) => to.startsWith(`${what}/`))) return ON.includes(host) || requests.some((call) => hostOf(call.address) === host) ? 'allowed' : 'NOT ON THE LIST'
  if (OURS.includes(host)) return 'ours'
  if (ON.includes(host) || (!host.includes(':') && callIsOff(ON.filter((to) => to.includes('.')), address(what)))) return 'allowed'
  return 'NOT ON THE LIST'
}

const people = kinds.map(person)
for (const me of people.filter(({ kind }) => kind.startsWith('old'))) await fromOrca(me)
await listen()
const runs = await Promise.all(people.map(session))
let bad = 0
for (const one of runs) {
  const { seen, count } = record(one)
  const rows = new Map()
  for (const { what, program, when } of seen) {
    const key = `${verdict(what)}  ${what}  by ${program}`
    rows.set(key, (rows.get(key) ?? new Set()).add(when))
  }
  const { me, faults } = one
  const hosts = new Set(seen.map(({ what }) => hostOf(what)))
  const gh = fs.existsSync(`${me.home}/seen/gh`) ? fs.readFileSync(`${me.home}/seen/gh`, 'utf8') : ''
  if (/stablyai/.test(gh)) faults.push(`gh was asked: ${gh.split('\n').filter((line) => /stablyai/.test(line))[0]}`)
  for (const name of THEIRS) if (!hosts.has(name)) faults.push(`${name} was not called, so a user's program is stopped`)
  for (const key of rows.keys()) if (/^(OFF|NOT)/.test(key)) faults.push(key)
  // The window app does not sign in here, because this container has no protected storage for it.
  if (OURS.length && me.kind === 'server' && !OURS.some((name) => hosts.has(name))) faults.push('the sign-in did not call our address')
  if (me.kind.startsWith('old')) {
    const probes = fs.readdirSync(`${me.home}/probe`).map((name) => JSON.parse(fs.readFileSync(`${me.home}/probe/${name}`, 'utf8')))
    console.log(`tried from inside: ${probes.map((one) => `${path.basename(one.program)} (${one.ways.length} ways)`).join(', ')}`)
    if (!hosts.has(CONTROL)) faults.push('the try from inside did not reach the recorder, so it proves nothing')
    for (const one of probes) {
      if (!one.gate) faults.push(`no gate in ${one.program}`)
      faults.push(...one.open.map((how) => `a file of the user does not load in ${path.basename(one.program)}: ${how}`))
      faults.push(...one.went.map((how) => `from inside ${path.basename(one.program)}: ${how}`))
    }
    if (!probes.some((one) => (me.kind === 'old-server' ? /daemon/ : /browser/).test(one.program))) faults.push(`no try from inside the ${me.kind === 'old-server' ? 'terminal helper' : 'window app'}`)
  }
  console.log(`\n=== ${me.kind}: ${one.seconds} s, ${count} processes watched`)
  for (const [key, times] of [...rows].sort()) console.log(`  ${key}  | ${[...times].join(', ')}`)
  console.log(`  gh was asked ${gh.split('\n').length - 1} times`)
  for (const text of one.said) console.log(`  click ${text}`)
  console.log(faults.length ? `RED ${faults.length}\n  ${[...new Set(faults)].join('\n  ')}` : 'green')
  bad += faults.length
}
// The browser engine asks for names in a way that the record of the system does not show, so all names are held against the list too.
const loose = names.filter((name) => /OFF|NOT/.test(verdict(name)))
const gone = requests.filter((call) => !call.uid && /OFF|NOT/.test(verdict(call.address))).map((call) => call.address)
console.log(`\nall names asked: ${names.join(' ')}`)
if (loose.length || gone.length) console.log(`RED names ${[...new Set([...loose, ...gone])].join(' ')}`)
process.exit(bad + loose.length + gone.length ? 1 : 0)
