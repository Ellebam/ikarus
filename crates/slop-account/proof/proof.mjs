// Runs inside the closed container, started by run.sh. It drives the unchanged command, server and
// relay of Orca against the account service. All people, computers, phones and keys are made up.
import assert from 'node:assert/strict'
import { execFileSync, spawn, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { closeSync, existsSync, openSync, readFileSync, rmSync, writeFileSync, writeSync } from 'node:fs'
import https from 'node:https'

const RUN = '/t/run'
const HERE = '/t/proof'
const DATA = process.argv[2] === 'full' ? '/t/small/data' : `${RUN}/data`
const ORCA = `${execFileSync('sh', ['-c', 'echo /t/srv/*/bin/orca-ide']).toString().trim()}`
const LOGIN = 'https://login.ikarus.test'
const PAGE = 'https://private.ikarus.test'
const MINUTE = 60
const DAY = 24 * 60 * MINUTE
const people = { ann: '127.0.0.21', ben: '127.0.0.22', eve: '127.0.0.23' }
const owners = { pc1: 'ann', pc2: 'ann', pc3: 'ben' }
const say = (text) => console.log(`  ok  ${text}`)
const sleep = (ms) => new Promise((done) => setTimeout(done, ms))
const sh = (command) => execFileSync('bash', ['-c', command], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] })

async function until(what, check, seconds = 20) {
  for (const end = Date.now() + seconds * 1000; Date.now() < end; await sleep(50)) {
    const found = await check()
    if (found) return found
  }
  throw new Error(`waited ${seconds} s for ${what}`)
}

// ---- processes -------------------------------------------------------------------------------

const running = new Map()
/** Moves the clock of one unchanged program, also while it runs. */
function clock(name, seconds) {
  const shift = Buffer.alloc(8)
  shift.writeBigInt64LE(BigInt(seconds))
  const path = `${RUN}/clock-${name}`
  if (!existsSync(path)) writeFileSync(path, Buffer.alloc(8))
  // In place, because the programs look at this very file.
  const file = openSync(path, 'r+')
  writeSync(file, shift, 0, 8, 0)
  closeSync(file)
}

const timeOf = (name) => ({ LD_PRELOAD: '/t/clock.so', PROOF_CLOCK: `${RUN}/clock-${name}` })

function start(name, user, command, env = {}) {
  if (!existsSync(`${RUN}/clock-${name}`)) clock(name, 0)
  const set = Object.entries({ ...timeOf(name), ...env }).map(([key, value]) => `${key}='${value}'`).join(' ')
  const child = spawn('setsid', ['setpriv', '--reuid', user, '--regid', user, '--init-groups', 'env', '-C', '/', 'bash', '-c', `exec env ${set} ${command} >>${RUN}/${name}.log 2>&1`], { stdio: 'ignore' })
  running.set(name, child)
  child.on('exit', () => running.get(name) === child && running.delete(name))
  return child
}

async function stop(name) {
  const child = running.get(name)
  if (!child) return
  const gone = new Promise((done) => child.once('exit', done))
  try { process.kill(-child.pid, 'SIGKILL') } catch { child.kill('SIGKILL') }
  await gone
}

const service = (args) => `/t/ikarus-account --data ${DATA} ${args}`
const serve = service(`serve --sockets ${RUN}/sockets --issuer ${LOGIN} --page ${PAGE}`)
const manage = (args) => spawnSync('setpriv', ['--reuid', 'acct', '--regid', 'acct', '--init-groups', 'bash', '-c', service(args)], { encoding: 'utf8' })
const alive = () => spawnSync('curl', ['-sf', '--max-time', '2', '--unix-socket', `${RUN}/sockets/relay/socket`, 'http://x/jwks']).status === 0
const startService = async () => { start('service', 'acct', serve); await until('the service', alive) }

async function world(pcs = ['pc1']) {
  for (const name of [...running.keys()]) await stop(name)
  sh(`pkill -KILL -u pc1,pc2,pc3,fopen,fprivate,frelay,acct || true
    cd ${RUN}; rm -rf ${DATA} calls.jsonl clock-* lose-* *.log offer-* sockets /home/pc?/* /home/pc?/.[a-z]*
    for side in open private relay; do install -d -o acct -g f$side -m 2750 sockets/$side; done
    install -d -o acct -g acct -m 700 ${DATA}; touch calls.jsonl service.log; chown fopen calls.jsonl; chown acct service.log; chmod 1777 .
    su postgres -c "psql -qc 'DROP DATABASE IF EXISTS relay' -c 'CREATE DATABASE relay'"`)
  clocks(0)
  for (const person of ['ann', 'ben']) for (const word of ['connect', 'allow']) assert.equal(manage(`${word} ${person}@example.invalid`).status, 0)
  await startService()
  for (const side of ['open', 'private', 'relay']) start(`front-${side}`, `f${side}`, `node ${HERE}/front.mjs ${side}`)
  await startRelay()
  await Promise.all(pcs.map(startPc))
}

async function startRelay() {
  const key = createHash('sha256').update('made up').digest('base64')
  start('relay', 'frelay', 'node /t/orca/cloud/apps/relay/dist/index.js', {
    PORT: 8080, DATABASE_URL: 'postgres://postgres@127.0.0.1/relay',
    ORCA_RELAY_PUBLIC_URL: 'https://relay.ikarus.test', ORCA_RELAY_CELL_URL: 'https://relay.ikarus.test',
    ORCA_RELAY_AUTH_ISSUER: LOGIN, ORCA_RELAY_JWKS_URL: 'http://127.0.0.1:8081/jwks', ORCA_RELAY_ADMIN_JWKS_URL: 'http://127.0.0.1:8081/jwks',
    ORCA_RELAY_ASSIGNMENT_SIGNING_KEY: key, ORCA_RELAY_ADMIN_AUDIENCE: 'https://admin.ikarus.test', ORCA_RELAY_DEPLOY_SERVICE_ACCOUNT: 'deploy@example.invalid'
  })
  await until('the relay', () => fetch('http://127.0.0.1:8080/v1/regions').then((r) => r.ok, () => false))
}

// ---- computers and phones --------------------------------------------------------------------

const home = (pc) => ({
  HOME: `/home/${pc}`, PATH: '/usr/local/bin:/usr/bin:/bin', SHELL: '/bin/bash', DO_NOT_TRACK: '1', ORCA_TELEMETRY_DISABLED: '1',
  NODE_EXTRA_CA_CERTS: `${RUN}/ca.crt`, ORCA_CLOUD_API_URL: LOGIN, ORCA_CLOUD_AUTH_URL: PAGE, ORCA_RELAY_URL: 'https://relay.ikarus.test'
})

async function startPc(pc, env = {}) {
  start(pc, pc, `${ORCA} serve --port ${6767 + Number(pc.slice(2))} --json`, { ...home(pc), ...env })
  await until(pc, async () => /sign|Sign/.test((await orca(pc, 'auth status')).text), 40)
}

/** One command of the unchanged `orca-ide` on a computer. */
function orca(pc, args, onText = () => {}) {
  const set = Object.entries(home(pc)).map(([key, value]) => `${key}='${value}'`).join(' ')
  const child = spawn('setpriv', ['--reuid', pc, '--regid', pc, '--init-groups', 'env', '-C', `/home/${pc}`, 'bash', '-c', `exec env ${set} ${ORCA} ${args}`])
  let text = ''
  for (const stream of [child.stdout, child.stderr]) stream.on('data', (part) => { text += part; onText(text, child) })
  const late = setTimeout(() => child.kill('SIGKILL'), 60_000)
  return new Promise((done) => child.on('exit', (code) => { clearTimeout(late); done({ code, text }) }))
}

const calls = (path) => readFileSync(`${RUN}/calls.jsonl`, 'utf8').trim().split('\n').filter(Boolean).map((line) => JSON.parse(line)).filter((call) => !path || call.call.endsWith(path))
const last = (path) => calls(path).at(-1)

/** Starts a sign-in on a computer and lets a person answer on the private page. */
async function login(pc, { person = owners[pc], answer = 'yes' } = {}) {
  let tapped
  const result = await orca(pc, 'auth login', (text) => {
    const code = text.match(/code: {2}([A-Z0-9]{4}-[A-Z0-9]{4})/)?.[1]
    if (code && !tapped) tapped = tap(person, code, answer)
  })
  return { ...result, page: await tapped, session: last('/auth/session')?.answer }
}

/** Sets the clocks of these programs to the same time. */
const clocks = (seconds, names = ['pc1', 'pc2', 'pc3', 'service', 'relay', 'phone']) => names.forEach((name) => clock(name, seconds))

/** Drops the relay for a moment. Each computer comes back and asks for a new relay pass at once. */
async function wake(path = '/auth/refresh', more = 1, seconds = 40) {
  const before = calls(path).length
  await stop('relay')
  await startRelay()
  return until(`${path} after the relay came back`, () => calls(path).length >= before + more && last(path), seconds)
}

const signedIn = async (pc) => (await orca(pc, 'auth status')).code === 0
const pair = (pc, more = '') => orca(pc, `pair --mobile --relay ${more} --json`)

async function offer(pc) {
  const made = await pair(pc, '--rotate')
  assert.equal(made.code, 0, made.text)
  return { ...JSON.parse(made.text.slice(made.text.indexOf('{'))) }
}

const BUN = sh('ls -d /t/orca/cloud/node_modules/.pnpm/@oven+bun-linux-x64*/node_modules/@oven/bun-linux-x64/bin/bun').trim().split('\n')[0]
let phones = 0
/** A phone that has only the relay. */
function phone(offer, hold = 0) {
  const file = `${RUN}/offer-${++phones}`
  writeFileSync(file, JSON.stringify(offer))
  const child = spawn('env', ['-C', '/t/orca', `NODE_EXTRA_CA_CERTS=${RUN}/ca.crt`, ...Object.entries(timeOf('phone')).map(([key, value]) => `${key}=${value}`), 'timeout', String(hold + 25), BUN, 'phone.ts', file, String(hold)])
  let text = ''
  child.stdout.on('data', (part) => { text += part })
  child.stderr.on('data', (part) => { text += part })
  const done = new Promise((end) => child.on('exit', (code) => end({ code, text })))
  return hold ? { done, text: () => text, child } : done
}
const answers = async (pc) => {
  const made = await offer(pc)
  const result = await phone(made)
  assert.equal(result.code, 0, `${pc}: ${result.text}`)
  return made
}

// ---- plain calls, as an attacker makes them --------------------------------------------------

function ask(url, { method = 'POST', from = '127.0.0.31', headers = {}, body = '' } = {}) {
  const { hostname, pathname, search } = new URL(url)
  return new Promise((done, fail) => {
    const host = hostname === 'private.ikarus.test' ? '127.0.0.2' : '127.0.0.1'
    const call = https.request({ host, servername: hostname, path: pathname + search, method, localAddress: from, ca: readFileSync(`${RUN}/ca.crt`), headers: { host: hostname, 'content-length': Buffer.byteLength(body), ...headers }, agent: false }, async (back) => {
      let text = ''
      for await (const part of back) text += part
      let json
      try { json = JSON.parse(text) } catch { json = {} }
      done({ status: back.statusCode, text, json })
    })
    call.on('error', fail)
    call.end(body)
  })
}
const post = (path, body, pass, from) => ask(`${LOGIN}${path}`, { from, body: JSON.stringify(body), headers: { 'content-type': 'application/json', ...(pass ? { authorization: `Bearer ${pass}` } : {}) } })
const AUTH = '/v1/desktop/auth'
const REQUESTS = '/v1/server-sign-in/requests'

async function tap(person, code, answer) {
  const from = people[person]
  const send = (path, fields) => ask(`${PAGE}${path}`, { from, body: new URLSearchParams(fields).toString(), headers: { origin: PAGE, 'sec-fetch-site': 'same-origin' } })
  const form = (page) => page.text.match(/name="form" value="([^"]+)"/)?.[1]
  const opened = await ask(`${PAGE}/`, { method: 'GET', from })
  if (opened.status !== 200) return opened
  const found = await send('/look', { code, form: form(opened) })
  return found.status === 200 ? await send('/answer', { answer, form: form(found) }) : found
}

const VERIFIER = 'made-up-verifier-of-an-attacker-or-a-killed-step'
const keyOf = (name) => createHash('sha256').update(name).digest()
const number = (key) => createHash('sha256').update(key).digest('base64url').slice(0, 16)
const startBody = { clientId: 'orca-server', codeChallenge: createHash('sha256').update(VERIFIER).digest('base64url'), codeChallengeMethod: 'S256', state: 'state-of-the-proof', nonce: 'nonce-of-the-proof', localProfileId: 'local', machineLabel: 'box', machinePlatform: 'linux' }
const sessionBody = (code, machine = 'machine-of-the-proof') => ({ ...code, codeVerifier: VERIFIER, state: startBody.state, nonce: startBody.nonce, localProfileId: 'local', machineId: machine, computerKey: keyOf(machine).toString('base64') })
const claim = ({ requestId, claimToken }) => ({ requestId, claimToken })
const relayBody = (machine = 'machine-of-the-proof') => ({ relayHostId: number(keyOf(machine)), hostPublicKeyB64: keyOf(machine).toString('base64') })
const live = () => manage('show').stdout.split('\n').filter((line) => line.startsWith('  computer ')).length

// ---- the parts -------------------------------------------------------------------------------

const parts = {
  async round() {
    await world()
    const no = await login('pc1', { answer: 'no' })
    assert.match(no.text, /declined/)
    const stopped = await orca('pc1', 'auth login', (text, child) => /code: {2}/.test(text) && setTimeout(() => child.kill('SIGINT'), 300))
    assert.notEqual(stopped.code, 0)
    await until('the stop', () => last('/requests/close')?.status === 200)
    assert(!await signedIn('pc1'))
    say('refused and stopped, nobody is signed in')
    const yes = await login('pc1')
    assert.equal(yes.code, 0, yes.text)
    await answers('pc1')
    say('signed in with a code confirmed on our page, a phone got its answer over the relay alone')
    clocks(61 * MINUTE)
    assert.equal((await wake()).status, 200)
    await answers('pc1')
    say('renewed, and a phone gets its answer again')
    assert.equal((await orca('pc1', 'auth logout')).code, 0)
    assert.equal(last('/auth/logout').status, 200)
    assert.equal(live(), 0)
    assert.notEqual((await pair('pc1')).code, 0)
    const pass = calls('/auth/refresh').at(-1).answer.accessToken
    assert.equal((await post(`${AUTH}/capabilities`, {}, pass)).status, 401)
    say('signed out, and the access pass is refused at once')
    assert.equal((await login('pc1')).code, 0)
    await answers('pc1')
    say('came back')
  },

  async clock() {
    await world()
    const { session } = await login('pc1')
    // The answer of a renewal is lost once. Orca asks again with the old pass.
    writeFileSync(`${RUN}/lose-v1-desktop-auth-refresh`, 'once')
    sh(`chown fopen ${RUN}/lose-*`)
    clocks(61 * MINUTE)
    await wake('/auth/refresh', 2)
    await answers('pc1')
    const two = calls('/auth/refresh')
    assert.deepEqual(two.map((call) => [call.ask.refreshToken, call.status, call.lost]), [[session.refreshToken, 200, true], [session.refreshToken, 200, false]])
    assert(await signedIn('pc1'))
    say('a lost answer of a renewal is repaired within five minutes, and the renewal counts once')
    // Each renewal gives thirty new days.
    for (const days of [29, 58]) {
      clocks(days * DAY)
      assert.equal((await wake()).status, 200)
      await answers('pc1')
    }
    assert(await signedIn('pc1'))
    clocks(88 * DAY + 5 * MINUTE)
    assert.equal((await wake()).status, 401)
    assert(!await signedIn('pc1'))
    say('two times 29 days go well, 30 days without a renewal end the sign-in')
  },

  /** Clocks that are wrong by some minutes, each alone. */
  async skew(chosen) {
    for (const minutes of [4, -4]) {
      await world()
      const name = chosen
      clocks(90 * DAY)
      clock(name, 90 * DAY + minutes * MINUTE)
      // The offer for a new phone ends by the clock of the relay, and the phone checks that itself.
      if (name === 'relay') clock('phone', 90 * DAY + minutes * MINUTE)
      assert.equal((await login('pc1')).code, 0, `${name} ${minutes}`)
      await answers('pc1')
      say(`the clock of ${name} is wrong by ${minutes} minutes, and sign-in and phone work`)
    }
  },

  /** The answer is lost, and the computer comes back only after the five minutes. */
  async lost() {
    await world()
    assert.equal((await login('pc1')).code, 0)
    writeFileSync(`${RUN}/lose-v1-desktop-auth-refresh`, 'always')
    clocks(61 * MINUTE)
    const gone = await wake()
    assert.deepEqual([gone.status, gone.lost], [200, true])
    rmSync(`${RUN}/lose-v1-desktop-auth-refresh`)
    clocks(67 * MINUTE)
    assert.equal((await wake()).status, 401)
    assert(!await signedIn('pc1'))
    assert.equal(live(), 0)
    assert.equal((await login('pc1')).code, 0)
    say('a lost answer and more than five minutes need one new tap, and the tap works')
  },

  async theft() {
    await world()
    const { session } = await login('pc1')
    clocks(61 * MINUTE)
    const now = (await wake()).answer
    await answers('pc1')
    const stolen = await post(`${AUTH}/refresh`, { refreshToken: session.refreshToken })
    assert.deepEqual([stolen.status, stolen.json], [401, { error: 'invalid_refresh_token' }])
    assert.equal((await post(`${AUTH}/capabilities`, {}, now.accessToken)).status, 401)
    assert.equal(live(), 0)
    clocks(125 * MINUTE)
    assert.equal((await wake()).status, 401)
    assert(!await signedIn('pc1'))
    say('an old pass from a thief ends the whole sign-in, also for the real computer')
    // The thief is faster than the computer, which comes two minutes later.
    const again = (await login('pc1')).session
    await answers('pc1')
    clocks(184 * MINUTE)
    const thief = (await post(`${AUTH}/refresh`, { refreshToken: again.refreshToken })).json
    clocks(186 * MINUTE)
    assert.equal((await wake()).status, 200)
    assert.equal((await post(`${AUTH}/capabilities`, {}, thief.accessToken)).status, 401)
    assert.equal(live(), 0)
    say('a faster thief is thrown out at the first use, together with the sign-in')
  },

  /** A sign-in belongs to the one computer that a person confirmed. */
  async moved() {
    await world()
    const signedOut = () => until('the end of the sign-in on the computer', async () => !await signedIn('pc1'), 40)
    const { session } = await login('pc1')
    await answers('pc1')
    const thief = await post(`${AUTH}/refresh`, { refreshToken: session.refreshToken, computerKey: keyOf('thief').toString('base64') })
    assert.deepEqual([thief.status, thief.json, live()], [401, { error: 'invalid_refresh_token' }, 0])
    clocks(61 * MINUTE)
    assert.equal((await wake()).status, 401)
    await signedOut()
    say('the newest pass serves no other computer, and the try ends the sign-in')
    // The same happens to a computer that lost its own key.
    assert.equal((await login('pc1')).code, 0)
    await answers('pc1')
    const { computerKey } = last('/auth/session').ask
    const child = running.get('pc1')
    const gone = new Promise((done) => child.once('exit', done))
    process.kill(-child.pid, 'SIGTERM')
    await gone
    sh('pkill -KILL -u pc1 || true; rm /home/pc1/.config/orca/orca-e2ee-keypair.json')
    await startPc('pc1')
    // Orca tells its key when it wants a relay pass, here for a phone.
    assert.notEqual((await pair('pc1')).code, 0)
    await signedOut()
    assert.equal(live(), 0)
    assert.equal((await login('pc1')).code, 0)
    assert.notEqual(last('/auth/session').ask.computerKey, computerKey)
    await answers('pc1')
    say('a computer with a new key needs one new tap, and the tap works')
  },

  async cross() {
    await world(['pc1', 'pc2', 'pc3'])
    const of = {}
    for (const pc of ['pc1', 'pc2', 'pc3']) {
      const done = await login(pc)
      assert.equal(done.code, 0, done.text)
      of[pc] = { ...done.session, key: last('/auth/session').ask.computerKey }
      of[pc].offer = await answers(pc)
      of[pc].relay = last('/auth/relay-token').answer.relayToken
    }
    assert.equal(live(), 3)
    assert.equal(of.pc1.cloud.userId, of.pc2.cloud.userId)
    assert.notEqual(of.pc1.cloud.userId, of.pc3.cloud.userId)
    say('two accounts, three computers and two phones work side by side')
    const body = (pc) => ({ relayHostId: number(Buffer.from(of[pc].key, 'base64')), hostPublicKeyB64: of[pc].key })
    const ben = of.pc3
    const refused = async (what, call, status) => {
      const { status: got, text } = await call
      assert.equal(got, status, `${what}: ${got} ${text}`)
      assert(!text.includes(of.pc1.cloud.userId) && !text.includes('ann@'), what)
      say(`refused: ${what}`)
    }
    // Ann starts a sign-in. Ben has the number of the request, and an own claim.
    const [mine, his] = [(await post(REQUESTS, startBody)).json, (await post(REQUESTS, startBody, ben.accessToken)).json]
    await refused('asks for another client', ask(`${LOGIN}${AUTH}/clients/orca-desktop`, { method: 'GET' }), 404)
    await refused('polls the request of the other', post(`${REQUESTS}/poll`, { ...claim(mine), claimToken: his.claimToken }), 404)
    await refused('stops the request of the other', post(`${REQUESTS}/close`, { ...claim(mine), claimToken: his.claimToken }), 404)
    assert.equal((await tap('ann', mine.userCode, 'yes')).status, 200)
    const { code, redirectUri } = (await post(`${REQUESTS}/poll`, claim(mine))).json
    await refused('takes the code without the secret of the computer', post(`${AUTH}/session`, { ...sessionBody({ code, redirectUri }), codeVerifier: 'of ben' }), 400)
    await refused('asks for a relay pass for the computer of the other', post(`${AUTH}/relay-token`, body('pc1'), ben.accessToken), 401)
    await refused('asks for a relay pass with the number of the other and the own key', post(`${AUTH}/relay-token`, { ...body('pc3'), relayHostId: body('pc1').relayHostId }, ben.accessToken), 400)
    await refused('signs the other out', post(`${AUTH}/logout`, { refreshToken: of.pc1.refreshToken }, ben.accessToken), 401)
    await refused('renews with an access pass', post(`${AUTH}/refresh`, { refreshToken: ben.accessToken }), 401)
    await refused('opens the page without being known', ask(`${PAGE}/`, { method: 'GET', from: '127.0.0.99' }), 403)
    await refused('opens the page as a person who is not on the list', ask(`${PAGE}/`, { method: 'GET', from: people.eve }), 403)
    await refused('names a person in an own header', ask(`${PAGE}/`, { method: 'GET', from: '127.0.0.99', headers: { 'tailscale-user-login': 'ann@example.invalid' } }), 403)
    const rights = (await post(`${AUTH}/capabilities`, { userId: of.pc1.cloud.userId }, ben.accessToken)).json
    assert.equal(rights.cloud.userId, ben.cloud.userId)
    say('a question for rights tells only of the own account')
    // At the relay: the pass of Ben for the computer of Ann, and his phone at her computer.
    const bearer = { authorization: `Bearer ${ben.relay}`, 'content-type': 'application/json' }
    const assign = (host) => ask('https://relay.ikarus.test/v1/assign', { headers: bearer, body: JSON.stringify({ v: 1, relayHostId: host }) })
    const other = await assign(body('pc1').relayHostId)
    // The relay itself limits how often one computer may ask.
    await until('a place for the own computer', async () => (await assign(body('pc3').relayHostId)).status === 200 || sleep(2000), 60)
    assert([400, 401, 403].includes(other.status), other.text)
    say(`refused at the relay: the pass of one computer for another (${other.status})`)
    const his_offer = structuredClone(of.pc3.offer)
    his_offer.as = { relay: { relayHostId: body('pc1').relayHostId }, publicKeyB64: of.pc1.key }
    assert.notEqual((await phone(his_offer)).code, 0)
    say('refused at the relay: the phone of one account at the computer of the other')
    await answers('pc1'); await answers('pc3')
    // Two computers of one account have an end of their own. Then the account goes off the list.
    assert.equal((await orca('pc2', 'auth logout')).code, 0)
    assert(await signedIn('pc1'))
    assert.equal(manage('remove ann@example.invalid').status, 0)
    assert.equal((await post(`${AUTH}/capabilities`, {}, of.pc1.accessToken)).status, 401)
    clocks(61 * MINUTE)
    await wake()
    await until('the end of the sign-in', async () => !await signedIn('pc1'))
    const back = tap('ann', mine.userCode, 'yes')
    assert.equal((await back).status, 403)
    await answers('pc3')
    say('a removed account is out at once, and the other one notices nothing')
  },

  async doors() {
    await world()
    const may = (user, side) => spawnSync('setpriv', ['--reuid', user, '--regid', user, '--init-groups', 'curl', '-s', '--max-time', '3', '-H', 'Tailscale-User-Login: ann@example.invalid', '-H', 'Host: private.ikarus.test', '--unix-socket', `${RUN}/sockets/${side}/socket`, 'http://x/']).status === 0
    for (const user of ['fopen', 'fprivate', 'frelay', 'pc1']) for (const side of ['open', 'private', 'relay']) assert.equal(may(user, side), user === `f${side}`, `${user} at ${side}`)
    say('each front reaches its own socket only, so the open front and the relay cannot tap')
    const files = sh(`find ${DATA} -type f -printf '%m %u %f\\n'`).trim().split('\n')
    assert(files.length > 1 && files.every((line) => line.startsWith('600 acct')), files.join())
    say('database and key are readable for the service alone')
    await stop('pc1')
    sh('pkill -KILL -u pc1 || true; rm -rf /home/pc1/* /home/pc1/.[a-z]*')
    await startPc('pc1', { ORCA_HEADLESS_SECRET_STORE: 'plaintext' })
    const before = calls().length
    const plain = await orca('pc1', 'auth login')
    assert.notEqual(plain.code, 0)
    assert.match(plain.text, /can't save your sign-in/)
    assert.equal(calls().length, before)
    say('a computer without protected storage is refused before it asks the service')
  },

  /** The disk of the service is full. It lets nobody in, and goes on by itself when there is room. */
  async full() {
    await world()
    const { session } = await login('pc1')
    await answers('pc1')
    sh('chmod 755 /t/small; dd if=/dev/zero of=/t/small/filler bs=4k 2>/dev/null || true')
    const refused = []
    for (let n = 0; n < 200 && refused.length < 3; n++) {
      const { status } = await post(REQUESTS, startBody, null, `127.1.0.${1 + n}`)
      if (status !== 200) refused.push(status)
    }
    assert.deepEqual(refused, [503, 503, 503])
    const before = live()
    assert.equal((await post(`${AUTH}/refresh`, { refreshToken: session.refreshToken })).status, 503)
    assert(await signedIn('pc1'))
    sh('rm /t/small/filler')
    assert.equal(live(), before)
    clocks(61 * MINUTE)
    assert.equal((await wake()).status, 200)
    await answers('pc1')
    say('a full disk lets nobody in and signs nobody out, and with room again all goes on')
  },

  /** Kills the service at every write of every step and starts it again. */
  async kill(chosen) {
    await world([])
    const relayPass = (session) => post(`${AUTH}/relay-token`, relayBody(), session.accessToken)
    const signIn = async () => {
      const request = (await post(REQUESTS, startBody, null, `127.1.${Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}`)).json
      assert.equal((await tap('ann', request.userCode, 'yes')).status, 200)
      const code = (await post(`${REQUESTS}/poll`, claim(request))).json
      return (await post(`${AUTH}/session`, sessionBody(code))).json
    }
    const usable = async (session, count) => {
      assert.equal((await relayPass(session)).status, 200)
      assert.equal(live(), count)
    }
    const fresh = async () => usable(await signIn(), 1)
    const steps = {
      start: { before: async () => ({}), act: () => post(REQUESTS, startBody), then: async () => { assert.equal((await post(REQUESTS, startBody)).status, 200); await fresh() } },
      yes: {
        before: async () => (await post(REQUESTS, startBody)).json, act: (request) => tap('ann', request.userCode, 'yes'),
        then: async (request) => {
          const state = (await post(`${REQUESTS}/poll`, claim(request))).json.status
          assert(['pending', 'approved'].includes(state), state)
          if (state === 'pending') assert.equal((await tap('ann', request.userCode, 'yes')).status, 200)
          const code = (await post(`${REQUESTS}/poll`, claim(request))).json
          await usable((await post(`${AUTH}/session`, sessionBody(code))).json, 1)
        }
      },
      code: {
        before: async () => { const request = (await post(REQUESTS, startBody)).json; await tap('ann', request.userCode, 'yes'); return request },
        act: (request) => post(`${REQUESTS}/poll`, claim(request)),
        then: async (request) => usable((await post(`${AUTH}/session`, sessionBody((await post(`${REQUESTS}/poll`, claim(request))).json))).json, 1)
      },
      'sign-in': {
        before: async () => { const request = (await post(REQUESTS, startBody)).json; await tap('ann', request.userCode, 'yes'); return (await post(`${REQUESTS}/poll`, claim(request))).json },
        act: (code) => post(`${AUTH}/session`, sessionBody(code)),
        then: async (code) => {
          const again = await post(`${AUTH}/session`, sessionBody(code))
          assert([200, 400].includes(again.status), again.text)
          assert(live() <= 1)
          if (again.status === 200) await usable(again.json, 1)
          await fresh()
        }
      },
      renewal: { before: signIn, act: (session) => post(`${AUTH}/refresh`, { refreshToken: session.refreshToken }), then: async (session) => { const again = await post(`${AUTH}/refresh`, { refreshToken: session.refreshToken }); assert.equal(again.status, 200, again.text); await usable(again.json, 1) } },
      relay: { before: signIn, act: relayPass, then: async (session) => usable(session, 1) },
      'sign-out': { before: signIn, act: (session) => post(`${AUTH}/logout`, { refreshToken: session.refreshToken }), then: async (session) => { assert.equal((await post(`${AUTH}/logout`, { refreshToken: session.refreshToken })).status, 200); assert.equal((await relayPass(session)).status, 401); assert.equal(live(), 0); await fresh() } }
    }
    for (const [name, step] of Object.entries(steps)) {
      if (chosen && !name.startsWith(chosen)) continue
      const state = await step.before()
      await stop('service')
      sh(`rm -rf ${RUN}/saved; cp -a ${DATA} ${RUN}/saved`)
      const kills = {}
      for (const [kind, point] of Object.entries({ writes: 'pwrite64', syncs: 'fsync,fdatasync', sends: 'sendto,writev,write' })) {
        for (let n = 1; ; n++) {
          assert(n < 60, `${name}: no end at ${point}`)
          await stop('service')
          sh(`rm -rf ${DATA}; cp -a ${RUN}/saved ${DATA}`)
          start('service', 'acct', `strace -f -qq -o /dev/null -e trace=${point} -e inject=${point}:signal=KILL:when=${n} ${serve}`)
          const up = await until('a start or a kill', () => (running.has('service') ? alive() && 'up' : 'killed'))
          const answer = up === 'up' ? await step.act(state).catch(() => null) : null
          const survived = running.has('service') && answer && answer.status < 500
          if (survived) { assert.equal(answer.status, 200, `${name}: ${answer.text}`); break }
          kills[kind] = n
          await stop('service')
          await startService()
          await step.then(state)
        }
      }
      assert(kills.writes && kills.syncs && kills.sends, `${name}: ${JSON.stringify(kills)}`)
      say(`${name}: killed at ${kills.writes} writes, ${kills.syncs} syncs and ${kills.sends} sends, and all went on`)
      await stop('service')
      await startService()
    }
  },

  /** Leaves everything running for an hour, to try it by hand with `docker exec`. */
  async hold() {
    await world(['pc1', 'pc3'])
    for (const pc of ['pc1', 'pc3']) {
      assert.equal((await login(pc)).code, 0)
      writeFileSync(`${RUN}/offer-${pc}`, JSON.stringify(await offer(pc)))
    }
    console.log('ready')
    await sleep(60 * 60 * 1000)
  },

  /** The signing key was stolen: a new key, and how soon everybody is back. */
  async key() {
    await world()
    await login('pc1')
    await answers('pc1')
    const { ask: { relayHostId }, answer: { relayToken } } = last('/auth/relay-token')
    const assign = () => ask('https://relay.ikarus.test/v1/assign', { headers: { authorization: `Bearer ${relayToken}`, 'content-type': 'application/json' }, body: JSON.stringify({ v: 1, relayHostId }) })
    // The relay itself limits how often one computer may ask, and an accepted pass passes that first.
    assert([200, 503].includes((await assign()).status))
    const began = Date.now()
    await stop('service')
    rmSync(`${DATA}/signing-key.der`)
    await startService()
    await wake('/auth/relay-token')
    assert.equal((await assign()).status, 401)
    await answers('pc1')
    assert(await signedIn('pc1'))
    say(`a pass of the old key is refused, and a phone is back after ${Math.round((Date.now() - began) / 1000)} s without a new sign-in`)
  },

  /**
   * How long an open connection of a phone lives after the sign-in ended at the service.
   * `deaf` is a computer that does not hear of it. By the real clock, so it takes minutes.
   */
  async linger(chosen) {
    await world()
    await login('pc1')
    const held = phone(await offer('pc1'), 900)
    await until('the phone', () => held.text().includes('answered'))
    if (chosen === 'deaf') {
      for (const call of ['relay-token', 'refresh', 'capabilities']) writeFileSync(`${RUN}/lose-v1-desktop-auth-${call}`, 'always')
    }
    const pass = calls('/auth/relay-token').filter((call) => call.status === 200).at(-1)
    const left = Math.round((pass.answer.expiresAt - Date.now()) / 1000)
    const began = Date.now()
    if (chosen === 'logout') await post(`${AUTH}/logout`, { refreshToken: last('/auth/session').answer.refreshToken })
    else manage('remove ann@example.invalid')
    await held.done
    say(`${chosen}: the open connection lived on for ${Math.round((Date.now() - began) / 1000)} s, its relay pass had ${left} s left (${held.text().trim().split('\n').at(-1)})`)
  }
}

/** Searches the log of the service for everything secret that went over the wires in this part. */
function cleanLog() {
  const log = readFileSync(`${RUN}/service.log`, 'utf8')
  const names = new Set(['accessToken', 'refreshToken', 'relayToken', 'claimToken', 'userCode', 'code', 'codeVerifier', 'computerKey', 'hostPublicKeyB64', 'state', 'nonce', 'email'])
  const secrets = new Set()
  const walk = (value, name) => {
    if (typeof value === 'string' && names.has(name) && value.length > 5) secrets.add(value)
    else if (value && typeof value === 'object') for (const [key, inner] of Object.entries(value)) walk(inner, key)
  }
  for (const call of calls()) walk(call)
  const key = readFileSync(`${DATA}/signing-key.der`)
  const spelled = [...secrets].flatMap((secret) => [secret, Buffer.from(secret).toString('base64').replace(/=+$/, ''), Buffer.from(secret).toString('hex'), createHash('sha256').update(secret).digest('hex'), createHash('sha256').update(secret).digest('base64url')])
  spelled.push(key.toString('hex').slice(0, 64), key.toString('base64').slice(0, 64), key.subarray(-32).toString('hex'))
  for (const text of spelled) assert(!log.includes(text), 'the log of the service holds a secret')
  if (secrets.size) say(`${secrets.size} passes, codes and keys went over the wires, none is in the ${log.trim().split('\n').length} lines of the log`)
}

const [name, chosen] = process.argv[2].split(':')
const began = Date.now()
console.log(`== ${process.argv[2]}`)
try {
  await parts[name](chosen)
  cleanLog()
  console.log(`PASS ${process.argv[2]} in ${Math.round((Date.now() - began) / 1000)} s`)
} catch (error) {
  console.log(`FAIL ${process.argv[2]}: ${error.stack}`)
  console.log(`-- last calls\n${calls().slice(-12).map((call) => `${new Date(call.at).toISOString()} ${call.status} ${call.call}`).join('\n')}`)
  for (const log of ['service', 'pc1', 'relay']) if (existsSync(`${RUN}/${log}.log`)) console.log(`-- ${log}\n${readFileSync(`${RUN}/${log}.log`, 'utf8').split('\n').slice(-8).join('\n').slice(-1500)}`)
  process.exitCode = 1
} finally {
  for (const each of [...running.keys()]) await stop(each)
  sh('pkill -KILL -u pc1,pc2,pc3 || true')
}
