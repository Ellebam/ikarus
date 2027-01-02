// Plays the first hour of Ikarus beside Orca on two closed computers and the way back: node fork/test/hour.mjs <first container> <second container> [hours]
// The first one runs the windows of both apps, the second one their servers. It stands outside the two, because it also starts a whole computer again.
// HOUR_ONE_WAY=1 connects only the first computer to the second one, never the other way, so each task starts on the first.
// HOUR_LOAD=4 keeps four cores of each computer busy beside the hour.
// HOUR_RUN gives a run its own person and address, HOUR_FAULTS plants faults, HOUR_RESTART=programs ends all programs instead of the computer.
import { spawn, spawnSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'

const [first, second, hours = '0'] = process.argv.slice(2)
const RUN = Number(process.env.HOUR_RUN ?? 0)
const LOAD = Number(process.env.HOUR_LOAD ?? 0)
const ONE_WAY = process.env.HOUR_ONE_WAY === '1'
const FAULTS = new Set((process.env.HOUR_FAULTS ?? '').split(',').filter(Boolean))
const fork = path.resolve(import.meta.dirname, '..')
const code = `/var/hour-code/${RUN}`
const home = `/home/hourr${RUN}`
const wait = (ms) => new Promise((done) => setTimeout(done, ms))
const begun = Date.now()
const since = (from) => `${((Date.now() - from) / 1000).toFixed(1)} s`
const say = (text) => console.log(`${String(Math.round((Date.now() - begun) / 1000)).padStart(5)} s  ${text}`)
let red = 0
let all = 0
function check(name, ok, detail = '') {
  all++
  if (!ok) red++
  say(`${ok ? 'ok ' : 'RED'} hour, ${name}${ok ? '' : `: ${String(typeof detail === 'string' ? detail : JSON.stringify(detail)).slice(0, 700)}`}`)
  return ok
}
const broken = (why) => {
  console.log(`BROKEN ${why}`)
  process.exit(3)
}
const docker = (...words) => {
  const done = spawnSync('docker', words, { encoding: 'utf8', maxBuffer: 1 << 26 })
  if (done.status !== 0) broken(`docker ${words.slice(0, 3).join(' ')}: ${done.stderr}`)
  return done.stdout
}

function computer(container, name, other, kind, n) {
  if (!container) broken('usage: node fork/test/hour.mjs <first container> <second container> [hours]')
  const [network] = Object.values(JSON.parse(docker('inspect', container))[0].NetworkSettings.Networks)
  // Each run has an address of its own, because both apps want one port.
  const address = RUN ? network.IPAddress.replace(/\d+$/, String(20 + RUN * 2 + n)) : network.IPAddress
  const step = (what, more = {}) => new Promise((done) => {
    const given = Object.entries({ REHEARSAL_RUN: RUN, IKARUS_APP: process.env.IKARUS_APP, IKARUS_SERVER: process.env.IKARUS_SERVER }).flatMap(([key, value]) => (value === undefined ? [] : ['-e', `${key}=${value}`]))
    // Only with more rights do these steps see which program asked, and to which app each one belongs.
    const child = spawn('docker', ['exec', ...(['names', 'stop', 'woke', 'leave', 'left'].includes(what) ? ['--privileged'] : []), ...given, container, 'node', '--no-warnings', `${code}/test/hour-inside.mjs`, what, JSON.stringify(more)], { stdio: ['ignore', 'pipe', 'pipe'] })
    let out = ''
    let wrong = ''
    child.stdout.on('data', (part) => (out += part))
    child.stderr.on('data', (part) => (wrong += part))
    child.on('exit', () => {
      try { done(JSON.parse(out.trim().split('\n').at(-1))) } catch { broken(`${name}, ${what}: ${(wrong || out).slice(-600)}`) }
    })
  })
  const ask = (app, ...args) => step('ask', { app, kind, args })
  const look = (app, ...args) => step('ask', { app, kind, args, quiet: true })
  return { container, name, other, kind, address, step, ask, look, start: (app) => step('start', { app, kind, address }), lead: {}, run: {} }
}
const one = computer(first, 'one', 'two', 'window', 0)
const two = computer(second, 'two', 'one', 'server', 1)
const both = [one, two]
const apps = ['orca', 'ikarus']
const farOf = (near) => (near === one ? two : one)
const each = (list, work) => Promise.all(list.map(work))
const pairs = both.flatMap((near) => apps.map((app) => [near, app]))
/** Where tasks for the other computer start. */
const askers = pairs.filter(([near]) => !ONE_WAY || near === one)

/** A terminal that leads, and the list that its tasks belong to. After a restart a new terminal takes the same list over. */
async function lead(near, app) {
  const made = await near.ask(app, 'terminal', 'create', '--worktree', `path:${home}/work/demo`, '--title', 'lead', '--keep-open')
  near.lead[app] = made.result?.terminal?.handle ?? made.result?.handle
  const list = near.run[app] ? await near.ask(app, 'orchestration', 'run-use', '--id', near.run[app], '--from', near.lead[app]) : await near.ask(app, 'orchestration', 'run-create', '--objective', 'hour', '--from', near.lead[app], '--full')
  if (!list.ok) broken(`${app} on ${near.name} has no list of tasks: ${JSON.stringify([made, list]).slice(0, 600)}`)
  near.run[app] ??= list.result.run?.id ?? list.result.runId
}

const tasks = []
let number = 0
const inbox = async (near, app) => (await near.look(app, 'orchestration', 'inbox', '--run', near.run[app], '--full', '--limit', '500')).result?.messages ?? []
const holds = (word) => new RegExp(`\\b${word}\\b`)
const questions = (rows, word) => rows.filter((row) => row.type === 'question' && holds(word).test(row.body ?? row.subject))
// The app passes on a second result of a finished task as a status with the same subject.
const results = (rows, word) => rows.filter((row) => ['worker_done', 'status'].includes(row.type) && new RegExp(`^Done ${word}\\b`).test(row.subject))
async function until(look, seconds = 90) {
  for (const end = Date.now() + seconds * 1000; Date.now() < end; await wait(400)) {
    const found = await look()
    if (found) return found
  }
  return undefined
}
/** Starts a task on the other computer and waits for its question. */
async function begin(near, app, word, more = '', far = farOf(near)) {
  const task = { near, far, app, word: `${word}${(number += 1)}`, at: Date.now() }
  tasks.push(task)
  const line = ['orchestration', 'worker-start', ...(far === near ? [] : ['--on', near.other]), '--spec', `The word of this task is ${task.word}. ${more}Ask which colour it has.`, '--agent', 'claude', '--repo', `path:${home}/work/demo`, '--worktree', 'new-top-level', '--name', task.word.toLowerCase(), '--run', near.run[app], '--from', near.lead[app], '--timeout-ms', '80000']
  task.start = await near.ask(app, ...line)
  if (word === 'StartTwice') await near.ask(app, ...line)
  if (word === 'BothApps') await near.ask('orca', ...line.map((part) => (part === near.run[app] ? near.run.orca : part === near.lead[app] ? near.lead.orca : part)))
  if (!task.start.ok) return task
  task.question = (await until(async () => questions(await inbox(near, app), task.word)[0]))?.id
  return task
}
async function finish(task) {
  const { near, app, word } = task
  if (task.question) task.reply = await near.ask(app, 'orchestration', 'reply', '--id', task.question, '--body', `The colour is red${word}`, '--run', near.run[app], '--from', near.lead[app])
  task.result = task.reply?.ok && (await until(async () => results(await inbox(near, app), word)[0]))
  task.took = since(task.at)
  return task
}
const arrived = (task) => task.result?.body === `${task.word} is red${task.word}` || (task.result && new RegExp(`is red${task.word}\\b`).test(JSON.stringify(task.result)))
const why = (task) => ({ start: task.start?.error ?? (task.start?.result?.state === 'failed' ? task.start.result : task.start?.result?.state), question: task.question, reply: task.reply?.error ?? task.reply?.ok, result: task.result })
const whole = async (...words) => finish(await begin(...words))

/** What each of the two apps knows of a task, and what reached the agent. */
async function counts() {
  const known = new Map()
  await each(pairs, async ([near, app]) => known.set(`${near.name} ${app}`, await inbox(near, app)))
  const agents = new Map(await each(both, async (near) => [near.name, await near.step('worker')]))
  for (const task of tasks) {
    const { near, far, app, word } = task
    const here = known.get(`${near.name} ${app}`)
    const seen = agents.get(far.name)
    const ids = new Set(seen.filter((row) => row.what === 'brief' && holds(word).test(row.text)).map((row) => row.task))
    const got = {
      briefs: seen.filter((row) => row.what === 'brief' && holds(word).test(row.text)).length,
      questions: questions(here, word).length,
      answers: seen.filter((row) => row.what === 'mail' && ids.has(row.task) && new RegExp(`The colour is red${word}\\b`).test(row.message.body)).length,
      results: results(here, word).length
    }
    // A task that ran on a computer when that one went off may stay without an end, but nothing comes twice.
    for (const [what, count] of Object.entries(got)) check(`${word} in ${app} from ${near.name} to ${far.name}: ${task.slept ? 'never two' : 'one'} of its ${what}`, count === 1 || (task.slept && count === 0), `${count} ${what}`)
    const astray = [...known].filter(([place]) => place !== `${near.name} ${app}`).filter(([place, rows]) => place.endsWith(app === 'orca' ? 'ikarus' : 'orca') && [...questions(rows, word), ...results(rows, word)].length).map(([place]) => place)
    const wrong = seen.filter((row) => ids.has(row.task) && row.app !== app)
    check(`${word}: only in ${app}`, !astray.length && !wrong.length, `${astray.join(', ')} ${wrong.length} lines of the other app`)
  }
}

const answers = async (near, app) => (await near.look(app, 'status')).result?.runtime?.reachable === true
const across = async (near, app) => (ONE_WAY && near === two) || (await near.look(app, 'status', '--environment', near.other)).result?.runtime?.reachable === true
/** How long until both apps reach each other again, or nothing. */
const line = async (app, from) => ((await until(async () => (await each(both, (near) => across(near, app))).every(Boolean), 120)) ? Date.now() - from : undefined)
const times = {}
const note = (what, ms) => {
  times[what] = ms
  say(`    ${what}: ${ms === undefined ? 'never' : `${(ms / 1000).toFixed(1)} s`}`)
}

async function phase(name, work) {
  const from = Date.now()
  say(`--- ${name}`)
  await work()
  say(`--- ${name} took ${since(from)}`)
}

// --- the hour
for (const near of both) {
  docker('exec', near.container, 'mkdir', '-p', code)
  const packed = spawnSync('tar', ['-C', fork, '-cf', '-', 'test', 'brand.json', 'calls.json', 'own'], { maxBuffer: 1 << 28 })
  const sent = spawnSync('docker', ['exec', '-i', near.container, 'tar', '-C', code, '-xf', '-'], { input: packed.stdout })
  if (sent.status !== 0) broken(`no copy in ${near.container}: ${sent.stderr}`)
  if (spawnSync('docker', ['exec', near.container, 'curl', '-sS', '--max-time', '4', 'https://1.1.1.1']).status === 0) broken(`${near.container} has a way out`)
}
const addresses = () => RUN && each(both, (near) => spawnSync('docker', ['exec', '--privileged', near.container, 'ip', 'addr', 'add', `${near.address}/24`, 'dev', 'eth0']))
await addresses()
/** Programs that only keep the computer busy. They end with it, so a restart needs them again. */
const busy = (near) => { for (let n = 0; n < LOAD; n++) docker('exec', '-d', near.container, 'sh', '-c', 'while :; do :; done', 'hour-load') }
const rest = (near) => spawnSync('docker', ['exec', near.container, 'pkill', '-f', 'hour-load'])
if (LOAD) {
  both.forEach((near) => { rest(near); busy(near) })
  process.on('exit', () => both.forEach(rest))
}
const plant = async (name, near = one) => {
  if (!FAULTS.has(name)) return
  const done = await near.step('plant', { name })
  if (done.status !== 0) broken(`the fault ${name} did not take: ${done.said}`)
}
let before

await phase('two computers on which Orca was used for a while', async () => {
  await each(both, (near) => near.step('names'))
  before = await each(both, (near) => near.step('prepare'))
})

await phase('first start, Orca first', async () => {
  for (const app of apps) await each(both, async (near) => {
    if (app === 'ikarus' && near === two) await plant('one-key', two)
    const up = await near.start(app)
    check(`start: ${app} on ${near.name} answers`, up.ok, up.log)
    note(`start of ${app} on ${near.name}, ${near.kind}`, up.ms)
  })
  await each(pairs, async ([near, app]) => {
    const added = await near.ask(app, 'repo', 'add', '--path', `${home}/work/demo`)
    if (!added.ok) broken(`${app} on ${near.name} takes no project: ${JSON.stringify(added.error)}`)
  })
})

/** Switches the status of the agents in Ikarus. That status comes through the scripts of Orca, so no setting of an agent and no script of Orca may change. */
async function status(near, when, words) {
  const old = (await near.step('state')).theirs
  for (const word of words) {
    const said = await near.ask('ikarus', 'agent', 'hooks', word)
    if (!said.ok) broken(`Ikarus on ${near.name} does not switch the status ${word}: ${JSON.stringify(said.error)}`)
  }
  await plant('switch-writes', near)
  await wait(2000)
  const now = await near.step('state')
  const changed = [...new Set([...Object.keys(old), ...Object.keys(now.theirs)])].filter((place) => old[place] !== now.theirs[place])
  check(`${when}: the switch of the status on ${near.name} changes nothing of Orca and of the agents`, Object.keys(old).length > 0 && !changed.length, changed.join(', ') || 'nothing to compare')
  return now
}
// As the page says, directly after the first start. Without it nobody wakes a worker that waits when Ikarus starts again.
await phase('the status of the agents on in Ikarus', async () => {
  await each(both, async (near) => {
    const now = await status(near, 'first start', FAULTS.has('no-writers') ? [] : ['on', 'off', 'on'])
    check(`shared places: writers on ${near.name} came and were held`, ['.claude', '.codex', '.gemini'].every((name) => now.held.some((place) => place.startsWith(name))), now.held.join(', ') || 'none came')
  })
})

await phase('pairing', async () => {
  const keys = new Set()
  await each(apps, async (app) => {
    const offers = await each(both, (near) => near.ask(app, 'pair', '--address', near.address))
    for (const offer of offers) keys.add(JSON.parse(Buffer.from((offer.result?.pairingUrl ?? '').split('code=')[1] ?? 'bnVsbA', 'base64url'))?.publicKeyB64)
    await each(both, async (near, n) => {
      if (ONE_WAY && near === two) return check(`pairing: ${app} on two has no way to one`, (await two.ask(app, 'status', '--environment', 'one')).ok === false)
      const added = await near.ask(app, 'environment', 'add', '--name', near.other, '--pairing-code', offers[1 - n].result?.pairingUrl ?? '')
      check(`pairing: ${app} on ${near.name} takes the code of ${near.other}`, added.ok, added.error)
    })
  })
  check('pairing: each app has a key of its own on each computer', keys.size === 4 && !keys.has(undefined), `${keys.size} keys`)
  await plant('wide-address')
  await each(both, async (near) => {
    const open = (await near.step('listening')).filter((place) => place.endsWith(':6868'))
    check(`pairing: Ikarus on ${near.name} waits on one address`, open.join() === `${near.address}:6868`, open.join(', '))
  })
  await each(pairs, ([near, app]) => lead(near, app))
})

await phase('two tasks there and back in each app', async () => {
  // A fault with a great letter is the word of a task, and the agent or this file does it.
  const planted = [...FAULTS].filter((name) => /^[A-Z]/.test(name)).map((name) => [one, 'ikarus', name])
  for (const task of await each([...askers.map(([near, app]) => [near, app, 'Task']), ...planted], (words) => whole(...words))) {
    check(`tasks: ${task.word} from ${task.near.name} in ${task.app} came back`, arrived(task), why(task))
    say(`    ${task.word} took ${task.took}`)
  }
})

await phase('a note', async () => {
  const task = await whole(ONE_WAY ? one : two, 'ikarus', 'Note', FAULTS.has('no-note') ? '' : 'Look for the note with the word Heron and add a line. ', one)
  const kept = await one.step('notes')
  check('note: an agent found, wrote and saved it', arrived(task) && kept.log.includes(`Note of ${task.word}`) && kept.text.includes(`Seen by ${task.word}.`) && kept.open.trim() === '', kept)
  const folder = `${home}/.slop/cellar`
  const added = await one.ask('ikarus', 'repo', 'add', '--path', folder, '--kind', 'folder')
  const opened = await one.ask('ikarus', 'file', 'open', 'fields/garden/door.md', '--worktree', `path:${folder}`, '--focus')
  const page = await one.step('page', { text: FAULTS.has('another-note') ? 'Seen by nobody.' : `Seen by ${task.word}.` })
  check('note: the app shows it', added.ok === true && opened.ok === true && page.shows === true, { added: added.error, opened: opened.error, page })
  await plant('app-writes-note')
  await plant('a-call')
})

/** One app on one computer is off while a question is open there, and everybody else goes on. */
async function off(near, app) {
  const other = app === 'orca' ? 'ikarus' : 'orca'
  const open = await begin(one, app, 'Open')
  const stopped = FAULTS.has('wrong-off') ? other : app
  const ended = await near.step('stop', { app: stopped })
  check(`off: ${app} on ${near.name} is off`, ended.ended > 0 && !ended.still.length && !(await answers(near, app)), ended)
  say(`    ${app} on ${near.name} was gone after ${(ended.ms / 1000).toFixed(1)} s`)
  check(`off, ${app} on ${near.name}: ${app} on ${near.other} goes on`, await answers(farOf(near), app))
  await each(both, async (side) => {
    check(`off, ${app} on ${near.name}: ${other} on ${side.name} goes on`, (await answers(side, other)) && (await across(side, other)))
  })
  const meanwhile = await whole(ONE_WAY ? one : near, other, 'While')
  check(`off, ${app} on ${near.name}: a task of ${other} goes there and back`, arrived(meanwhile), why(meanwhile))
  const from = Date.now()
  if (FAULTS.has('slow-back')) await wait(61000)
  const up = await near.start(stopped)
  const back = await line(app, from)
  note(`restart of the app: ${app} on ${near.name} answers again`, up.ok ? up.ms : undefined)
  note(`restart of the app: ${app} on ${near.name} reaches ${near.other} again`, back)
  check(`off, ${app} on ${near.name}: back within a minute`, back < 60000, back === undefined ? 'never' : `${back} ms`)
  await lead(near, stopped)
  await finish(open)
  check(`off, ${app} on ${near.name}: the open task ${open.word} ends`, arrived(open), why(open))
}
await phase('each app off in turn', async () => {
  for (const [near, app] of pairs) await off(near, app)
})

if (Number(hours) > 0) {
  await phase(`${hours} hours of waiting and work`, async () => {
    const end = Date.now() + Number(hours) * 3600000
    let silent = 0
    let asked = 0
    for (let next = 0; Date.now() < end; await wait(20000)) {
      for (const [near, app] of pairs) {
        asked++
        const said = await near.look(app, 'status')
        if (said.result?.runtime?.reachable) continue
        silent++
        say(`    no answer of ${app} on ${near.name}: ${JSON.stringify(said).slice(0, 400)}`)
      }
      if (Date.now() < next) continue
      next = Date.now() + 15 * 60000
      for (const task of await each(askers, ([near, app]) => whole(near, app, 'Long'))) check(`long: ${task.word} from ${task.near.name} in ${task.app} came back`, arrived(task), why(task))
    }
    check('long: each status call got its answer', silent === 0, `${silent} of ${asked}`)
  })
}

/** The computer itself ends and starts again, and this time Ikarus is the first app. */
async function restart(near) {
  const far = farOf(near)
  const open = await each(apps, (app) => begin(ONE_WAY ? one : far, app, 'Sleep'))
  const from = Date.now()
  if (process.env.HOUR_RESTART === 'programs') docker('exec', near.container, 'sh', '-c', `pkill -KILL -u hourr${RUN}; true`)
  else docker('restart', '-t', '1', near.container)
  if (process.env.HOUR_RESTART !== 'programs') busy(near)
  await addresses()
  await near.step('names')
  await plant('a-rest', near)
  const woke = await near.step('woke')
  check(`restart of ${near.name}: no program ran on`, woke.running === 0, `${woke.running} programs`)
  for (const app of apps) check(`restart of ${near.name}: ${app} on ${far.name} goes on`, await answers(far, app))
  for (const app of ['ikarus', 'orca']) {
    const up = await near.start(app)
    check(`restart of ${near.name}, Ikarus first: ${app} answers`, up.ok, up.log)
  }
  await each(apps, async (app) => {
    const back = await line(app, from)
    note(`restart of the computer: ${app} on ${near.name} and ${far.name} reach each other`, back)
    check(`restart of ${near.name}: ${app} is back within two minutes`, back < 120000, `${back} ms`)
    await lead(near, app)
  })
  for (const task of await each(open, finish)) {
    task.slept = true
    say(`    the open task ${task.word} in ${task.app} ${arrived(task) ? 'ended by itself' : `did not end: ${JSON.stringify(why(task)).slice(0, 500)}`}`)
  }
  for (const task of await each(askers, ([side, app]) => whole(side, app, 'After'))) check(`restart of ${near.name}: a new task ${task.word} from ${task.near.name} in ${task.app}`, arrived(task), why(task))
}
await phase('restart of the second computer', () => restart(two))
await phase('restart of the first computer', () => restart(one))

await phase('each task once', counts)

await phase('the way back', async () => {
  const ready = await one.step('ready')
  await plant('own-command')
  const button = await one.step('removal')
  check('way back: the button that removes the app leaves Orca alone', button.ended === 'committed' && button.command === null && !/orca/i.test(button.advice ?? '') && button.changed.length === 0 && button.scripts > 0, button)
  await each(both, async (near) => {
    await status(near, 'way back', ['off'])
    const gone = await near.step('leave', { kind: near.kind, unlock: !FAULTS.has('no-unlock') })
    if (near === one) check('way back: Git still held a folder that Ikarus had made ready', ready.locked > 0 && gone.held > 0, { ready, gone })
    await plant('a-rest', near)
    await plant('a-file', near)
    if (FAULTS.has('orca-off') && near === one) await near.step('stop', { app: 'orca' })
    await wait(1500)
    const left = await near.step('left')
    check(`way back: no program of Ikarus runs on ${near.name}`, !left.programs.length && !left.ports.length, left)
    check(`way back: nothing of Ikarus is left on ${near.name}`, !left.files.length && !left.trees.length, left)
  })
  for (const near of both) check(`way back: Orca on ${near.name} answers and reaches ${near.other}`, (await answers(near, 'orca')) && (await across(near, 'orca')))
  for (const task of await each(ONE_WAY ? [one] : both, (near) => whole(near, 'orca', 'Later'))) check(`way back: a task of Orca from ${task.near.name} came back`, arrived(task), why(task))
})

await phase('what was written and called', async () => {
  await each(both, async (near, n) => {
    const now = await near.step('state')
    const old = before[n].shared
    const changed = [...new Set([...Object.keys(old), ...Object.keys(now.shared)])].filter((place) => old[place] !== now.shared[place])
    say(`    shared files on ${near.name} that differ after the hour, Orca ran too: ${changed.join(', ') || 'none'}`)
    const judged = await near.step('judge', { kind: `hour on ${near.name}`, near: both.map((side) => side.address) })
    for (const text of judged.lines) check(text.slice(4).split(': ').slice(0, 2).join(': '), text.startsWith('ok '), text)
    say(`    Ikarus and its agents on ${near.name} asked for ${judged.asked.join(', ') || 'no name or number'}`)
    check(`calls: nothing on ${near.name} outside the list`, judged.wrong.length === 0, judged.wrong.join(', '))
  })
})
console.log(JSON.stringify({ times }))
console.log(`${all - red} of ${all} ok after ${Math.round((Date.now() - begun) / 1000)} s`)
process.exit(red ? 1 : 0)
