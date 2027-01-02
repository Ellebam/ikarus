// Runs the built server as a service in a closed container with systemd, as root: node fork/linux/service.mjs groups|memory
// Expects the packages /srv/packages/orca.tar.gz and ikarus.tar.gz. Orca runs beside it as a service of the same account.
import { execFileSync, spawn, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import { connect } from 'node:net'
import path from 'node:path'
import { used } from './commands.mjs'
import { owner } from './owner.mjs'
import { changed, SERVER, sha } from './package.mjs'

const brand = JSON.parse(fs.readFileSync(new URL('../brand.json', import.meta.url), 'utf8'))
const CASE = process.argv[2]
/** What faults.mjs changes to see the checks turn red: a package, the name of the account or a step of a case. */
const plant = JSON.parse(process.env.PLANT ?? '{}')
const PACKAGES = { orca: plant.orca ?? '/srv/packages/orca.tar.gz', ikarus: plant.ikarus ?? '/srv/packages/ikarus.tar.gz' }
const SLICE = `${brand.linkWord}.slice`
const UNIT = { orca: 'orca-serve.service', ikarus: `${brand.linkWord}-serve.service` }
const PORT = { orca: '6768', ikarus: String(brand.port) }
const wait = (ms) => new Promise((done) => setTimeout(done, ms))
let red = 0
function check(name, ok, detail = '') {
  if (!ok) red++
  console.log(`${ok ? 'ok ' : 'RED'} ${CASE}: ${name}${ok || !detail ? '' : `: ${detail}`}`)
}
const broken = (why) => {
  console.log(`BROKEN ${CASE}: ${why}`)
  process.exit(3)
}
async function until(what, seconds, every = 250) {
  for (const end = Date.now() + seconds * 1000; Date.now() < end; await wait(every)) {
    const found = await what()
    if (found) return found
  }
  return undefined
}

/** One account for each case, so the cases run side by side. Lingering keeps its programs without a login. */
async function account(name) {
  if (!(await until(() => spawnSync('loginctl', ['list-users']).status === 0, 30))) broken('systemd did not come up')
  if (!fs.readFileSync('/sys/fs/cgroup/cgroup.subtree_control', 'utf8').includes('memory')) broken('systemd has no memory groups here, because something ran in the container before it was up')
  if (spawnSync('id', [name]).status === 0) {
    spawnSync('loginctl', ['disable-linger', name])
    spawnSync('loginctl', ['terminate-user', name])
    if (!(await until(() => spawnSync('userdel', ['-r', name]) && spawnSync('id', [name]).status !== 0, 20))) broken('the account of the last run stays')
    fs.rmSync(`/home/${name}`, { recursive: true, force: true })
  }
  // On a busy computer useradd gives up after 15 s behind the accounts of the other cases, so they queue up here.
  execFileSync('flock', ['-w', '120', '/run/accounts', 'useradd', '-m', '-s', '/bin/bash', name])
  const uid = Number(execFileSync('id', ['-u', name], { encoding: 'utf8' }))
  const who = { name, uid, home: `/home/${name}` }
  execFileSync('loginctl', ['enable-linger', name])
  return who
}
const own = (who) => ({
  uid: who.uid, gid: who.uid, cwd: who.home,
  env: { HOME: who.home, USER: who.name, LOGNAME: who.name, SHELL: '/bin/bash', LANG: 'C.UTF-8', PATH: `${who.home}/bin:/usr/local/bin:/usr/bin:/bin`, XDG_RUNTIME_DIR: `/run/user/${who.uid}` }
})
const as = (who, command, timeout = 60000, env = {}) => spawnSync(command[0], command.slice(1), { uid: who.uid, gid: who.uid, cwd: who.home, env: { ...own(who).env, ...env }, encoding: 'utf8', timeout })
const systemctl = (who, ...args) => as(who, ['systemctl', '--user', ...args])
const show = (who, unit, property) => systemctl(who, 'show', '--value', `--property=${property}`, unit).stdout.trim()
const OURS = '.local/share/ikarus-server'
/** The command sets Ikarus up in its own folder, the older cases unpack it themselves. */
const program = (who, app) => (app === 'ikarus' && who.command ? `${who.home}/${OURS}/current/bin/orca-ide` : `${who.home}/programs/${app}/bin/orca-ide`)
function cli(who, app, ...args) {
  const answer = as(who, [program(who, app), ...args, '--json'], 60000, app === 'ikarus' ? who.agent : {})
  try {
    return JSON.parse(answer.stdout)
  } catch {
    return { ok: false, error: answer.stderr || answer.stdout }
  }
}
/** Asks the server what no command asks. */
function call(who, app, method, params) {
  const { authToken, transports } = JSON.parse(fs.readFileSync(path.join(who.home, '.config', app === 'orca' ? 'orca' : brand.innerName, 'orca-runtime.json'), 'utf8'))
  return new Promise((done) => {
    const socket = connect(transports.find((one) => one.kind === 'unix').endpoint)
    let text = ''
    const end = (answer) => (socket.destroy(), done(answer))
    socket.setTimeout(20000, () => end('no answer'))
    socket.on('error', (error) => end(error.message))
    socket.on('close', () => done('the server hung up'))
    socket.on('data', (part) => {
      text += part
      const line = text.split('\n').find((one) => one.includes('"id":"case"'))
      if (line) end(line)
    })
    socket.write(`${JSON.stringify({ id: 'case', authToken, method, params })}\n`)
  })
}
/** On a busy computer a start took 68 seconds. No check is about its speed. */
const ready = (who, app) => until(() => cli(who, app, 'status').result?.runtime?.reachable, 180)

async function install(who, app) {
  const place = `${who.home}/programs/${app}`
  as(who, ['sh', '-c', 'mkdir -p "$0" && tar -C "$0" --strip-components=1 -xf "$1"', place, PACKAGES[app]])
  const made = as(who, [program(who, app), 'serve', 'service', 'install', '--command', program(who, app), '--port', PORT[app], '--bind', `127.77.${who.uid % 250}.1`])
  if (made.status !== 0 || !(await ready(who, app))) broken(`${app} did not start: ${made.stdout}${made.stderr}${systemctl(who, 'status', UNIT[app]).stdout}`)
}
async function world() {
  const who = await account(plant.account ?? `case-${CASE}`)
  if (!(await until(() => fs.existsSync(`/run/user/${who.uid}/bus`), 20))) broken('the account has no manager of its own')
  fs.mkdirSync(`${who.home}/bin`)
  for (const agent of ['claude', 'codex', 'opencode', 'agy']) {
    fs.copyFileSync(new URL('../test/agent.cjs', import.meta.url), `${who.home}/bin/${agent}`)
    fs.chmodSync(`${who.home}/bin/${agent}`, 0o755)
  }
  as(who, ['sh', '-c', 'mkdir -p seen work/demo && cd work/demo && git init -q -b main && git -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m a'])
  return who
}
/** A terminal that writes its process number into a file, and then does what it is told. */
async function terminal(who, app, name) {
  cli(who, app, 'repo', 'add', '--path', `${who.home}/work/demo`)
  const made = cli(who, app, 'terminal', 'create', '--worktree', `path:${who.home}/work/demo`)
  const handle = made.result?.terminal?.handle ?? made.result?.handle
  if (!handle) broken(`${app} opened no terminal: ${JSON.stringify(made.error ?? made.result).slice(0, 300)}`)
  await wait(1000)
  const file = `${who.home}/${name}`
  const type = (text) => cli(who, app, 'terminal', 'send', '--terminal', handle, '--text', text, '--enter')
  type(`echo $$ > ${file}`)
  const pid = await until(() => fs.existsSync(file) && Number(fs.readFileSync(file, 'utf8')), 20)
  if (!pid) broken(`the terminal of ${app} takes no text`)
  return { handle, pid, type }
}

/** Takes the way to the helper of the terminals away, so the server starts an agent in its own group. */
const NO_RELAY = [SERVER, /\?\.providerRelay\?(?=[\w$]+&&![\w$]+\.providerRelayKeep)/, '?.noRelay?']

/** An agent in a chat, without a terminal. `chatter.cjs` says which words make it work for long. */
async function chat(who, text, must = true) {
  fs.copyFileSync(new URL('chatter.cjs', import.meta.url), `${who.home}/bin/claude`)
  fs.chmodSync(`${who.home}/bin/claude`, 0o755)
  cli(who, 'ikarus', 'repo', 'add', '--path', `${who.home}/work/demo`)
  const made = cli(who, 'ikarus', 'agent', 'launch', '--agent', 'claude', '--surface', 'chat', '--worktree', `path:${who.home}/work/demo`, '--prompt', text)
  const seen = `${who.home}/chat-seen`
  const pid = made.ok && await until(() => fs.existsSync(seen) && Number(new RegExp(`^(\\d+) began .*${text}`, 'm').exec(fs.readFileSync(seen, 'utf8'))?.[1]), 60)
  if (!pid && must) broken(`no agent works in a chat: ${JSON.stringify(made).slice(0, 400)}`)
  return pid
}
const chats = (who) => cli(who, 'ikarus', 'agent', 'list').result?.agents ?? []

/** Every process of the account with its group below the manager of the account. */
function groups(who) {
  const root = `/user.slice/user-${who.uid}.slice/user@${who.uid}.service/`
  const found = []
  for (const pid of fs.readdirSync('/proc').filter((name) => /^\d+$/.test(name))) {
    try {
      if (fs.statSync(`/proc/${pid}`).uid !== who.uid) continue
      const group = fs.readFileSync(`/proc/${pid}/cgroup`, 'utf8').trim().replace(/^0::/, '')
      const line = fs.readFileSync(`/proc/${pid}/cmdline`, 'utf8').split('\0').join(' ').trim()
      const worth = Number(fs.readFileSync(`/proc/${pid}/oom_score_adj`, 'utf8'))
      found.push({ pid: Number(pid), group: group.startsWith(root) ? group.slice(root.length) : group, line, worth })
    } catch {}
  }
  return found
}
/** Ours are the processes that run from our folder or come from our terminal. */
const family = (all, pid) => all.filter((one) => one.pid === pid || parents(one.pid).includes(pid))
function parents(pid) {
  const line = []
  for (let at = pid; at > 1; ) {
    try {
      at = Number(/^PPid:\s*(\d+)/m.exec(fs.readFileSync(`/proc/${at}/status`, 'utf8'))[1])
    } catch {
      break
    }
    line.push(at)
  }
  return line
}
const some = (list) => list.slice(0, 6).map((one) => `${one.group} ${one.line.slice(0, 70)}`).join(' | ')

/** The command under test, with the address of this account as a person would add it. */
function onboard(who, ...args) {
  const run = as(who, ['ikarus', 'onboard', '--step', ...args], 300000)
  return { ok: run.status === 0, text: `${run.stdout}${run.stderr}`.trim() }
}
const from = (file) => ['service', '--from', file, '--checksum', sha(file)]
async function commanded() {
  const who = await world()
  who.command = true
  who.address = `127.77.${who.uid % 250}.1`
  const extra = `${who.home}/.config/systemd/user/${UNIT.ikarus}.d`
  as(who, ['mkdir', '-p', extra])
  fs.writeFileSync(`${extra}/address.conf`, `[Service]\nEnvironment=IKARUS_BIND_ADDRESS=${who.address}\n`)
  return who
}
async function setUp(who, file = PACKAGES.ikarus) {
  const made = onboard(who, ...from(file))
  if (!made.ok) broken(`the command did not set the service up: ${made.text}`)
  return made
}
const main = (who, app = 'ikarus') => show(who, UNIT[app], 'MainPID')
/** What runs from our folder and where, without numbers, so two starts can be compared. */
const shape = (who) => groups(who).filter((one) => one.line.includes(`/${OURS}/`) && !one.line.includes(' status ')).map((one) => `${one.group} ${one.line.split(' ').slice(0, 3).join(' ')}`.replace(/versions\/[0-9a-f]{64}/g, 'V').replace(/[0-9a-f]{8}[-_][0-9a-f-_]{27}|\d+/g, 'N')).sort().join('\n')
/** Ready again and nothing is there twice or missing. */
async function same(who, wanted, seconds = 90) {
  const good = await until(() => cli(who, 'ikarus', 'status').result?.runtime?.reachable && shape(who) === wanted, seconds, 1000)
  return good ? '' : `now ${shape(who)} and wanted ${wanted}`
}
const alive = (pid) => fs.existsSync(`/proc/${pid}`)
/** Files of the account outside of both apps, with their content. */
const others = (who) => as(who, ['sh', '-c', `find . \\( -path ./${OURS} -o -path ./.config/${brand.innerName} -o -path ./.ikarus -o -path ./ikarus -o -path ./.config/orca -o -path ./.orca -o -path ./orca -o -path './.cache' \\) -prune -o -type f ! -name 'pid-*' -print0 | sort -z | xargs -0 sha256sum`]).stdout
/** Kills at several moments of one step. Each time the next start must be clean. */
async function killed(step, moments, seconds) {
  const who = await commanded()
  await setUp(who)
  const term = await terminal(who, 'ikarus', 'pid-ikarus')
  const wanted = shape(who)
  if (wanted.split('\n').length < 3) broken(`only this runs: ${wanted}`)
  for (const moment of moments) {
    const when = typeof moment === 'number' ? `killed after ${moment} ms` : `killed when ${moment}`
    // Each moment is a fault of its own. The case restart shows what happens after too many in a short time.
    systemctl(who, 'reset-failed', UNIT.ikarus)
    await step(who, moment, when)
    const fault = await same(who, wanted, seconds)
    check(`${when}, the next start is clean`, fault === '', fault)
    check(`${when}, the terminal goes on`, alive(term.pid))
    const file = `${who.home}/still-${moments.indexOf(moment)}`
    term.type(`echo $$ > ${file}`)
    check(`${when}, the terminal still takes text`, Boolean(await until(() => fs.existsSync(file) && Number(fs.readFileSync(file, 'utf8')) === term.pid, 20)))
  }
  return who
}
/** When this container started, as its first process knows it. */
const boots = () => fs.readFileSync('/proc/1/stat', 'utf8').split(') ')[1].split(' ')[19]
const shoot = (who, whom = 'all') => systemctl(who, 'kill', '--signal=KILL', `--kill-whom=${whom}`, UNIT.ikarus)

/** A kill in the middle of a start and of a restart, once of every process and once of the first one alone. */
const kills = (whom) => [
  [`killed-start-${whom}`, () => killed(async (who, moment) => {
    systemctl(who, 'stop', UNIT.ikarus)
    systemctl(who, 'start', '--no-block', UNIT.ikarus)
    await wait(moment)
    shoot(who, whom)
  }, [50, 400, 1500, 4000])],
  [`killed-restart-${whom}`, () => killed(async (who, moment) => {
    systemctl(who, 'restart', '--no-block', UNIT.ikarus)
    await wait(moment)
    shoot(who, whom)
  }, [20, 200, 1000, 3000])]
]

const cases = {
  /** A plain run keeps what a person set up and starts nothing that a person did not want. */
  async plain() {
    const who = await commanded()
    const run = (more = {}) => {
      const text = as(who, ['ikarus', 'onboard', '--headless'], 300000, more).stdout
      return /^App: (.*)$/m.exec(text)?.[1] ?? `no line about the app in ${text}`
    }
    const off = () => show(who, UNIT.ikarus, 'ActiveState') !== 'active'
    const never = run()
    check('a plain run sets no service up', never.startsWith('Ikarus has no app of its own yet') && !fs.existsSync(`${who.home}/${OURS}`) && off(), never)
    const other = changed('ikarus', `next-${who.name}`, [[SERVER, ' does not listen for other computers, because ', ' does not listen for other computers now, because ']])
    const pipe = `${who.home}/package`
    as(who, ['mkfifo', pipe])
    const swap = spawn('sh', ['-c', 'cat "$1" > "$0"; sleep 2; while cat "$2" > "$0"; do sleep 0.3; done', pipe, PACKAGES.ikarus, other], { ...own(who), detached: true, stdio: 'ignore' })
    const made = onboard(who, 'service', '--from', pipe, '--checksum', sha(PACKAGES.ikarus))
    process.kill(-swap.pid, 'SIGKILL')
    const used = made.ok && fs.readFileSync(`${who.home}/${OURS}/current/${SERVER}`, 'utf8')
    check('a package that is swapped after its checksum was read is not used', made.ok && !used.includes('other computers now, because '), made.text)
    const inside = { ORCA_TERMINAL_HANDLE: 'term_made_up' }
    const here = as(who, ['ikarus', 'onboard', '--step', 'service'], 300000, inside)
    check('in a terminal of the app the command says where it works', here.status !== 0 && here.stderr.includes('Run it outside of them, for example in a login over SSH.'), here.stderr)
    check('in a terminal of the app a plain run leaves the service alone', run(inside).startsWith('left alone in a terminal of Orca or Ikarus'), run(inside))
    const before = main(who)
    const still = run()
    check('a plain run finds nothing to do', still.startsWith('ok, nothing changed, limit ') && main(who) === before, still)
    systemctl(who, 'disable', '--now', UNIT.ikarus)
    const left = run()
    check('a service that a person switched off stays off', left.startsWith('the service is switched off and stays so') && off(), left)
    const on = onboard(who, 'service')
    check('the command of its own switches it on', on.ok && !off() && show(who, UNIT.ikarus, 'UnitFileState') === 'enabled', on.text)
    const unit = `.config/systemd/user/${UNIT.ikarus}`
    as(who, ['sh', '-c', `systemctl --user stop ${UNIT.ikarus}; ln -sf /dev/null ${unit}; systemctl --user daemon-reload`])
    const masked = run()
    const asked = onboard(who, 'service')
    check('a masked service stays masked', masked.startsWith('the service is switched off and stays so') && !asked.ok && asked.text.startsWith(`You masked ${UNIT.ikarus}.`) && off() && fs.readlinkSync(`${who.home}/${unit}`) === '/dev/null', `${masked} | ${asked.text}`)
  },

  /** Set up, again, updated, taken away, again. Nothing of another app changes. */
  async twice() {
    const who = await commanded()
    await install(who, 'orca')
    const theirs = await terminal(who, 'orca', 'pid-orca')
    const [orca, before] = [main(who, 'orca'), others(who)]
    await setUp(who)
    const state = () => `${main(who)} ${as(who, ['sh', '-c', `find ${OURS} .config/systemd -printf '%p %T@ %l\\n' | sort`]).stdout}`
    const first = state()
    const [again, package_] = [onboard(who, 'service'), onboard(who, ...from(PACKAGES.ikarus))]
    check('a second run changes nothing', again.text.startsWith('ok, nothing changed') && package_.text.startsWith('ok, nothing changed') && state() === first, `${again.text} | ${package_.text}`)
    const ours = await terminal(who, 'ikarus', 'pid-ikarus')
    const next = changed('ikarus', `next-${who.name}`, [[SERVER, ' does not listen for other computers, because ', ' does not listen for other computers now, because ']])
    const old = main(who)
    const update = onboard(who, ...from(next))
    check('an update starts the new program', update.ok && update.text.startsWith('program updated') && main(who) !== old, update.text)
    ours.type('echo after > after')
    check('a terminal from before the update takes text after it', alive(ours.pid) && Boolean(await until(() => fs.existsSync(`${who.home}/work/demo/after`), 15)))
    const refused = onboard(who, 'service-off')
    check('it is not taken away while a terminal runs', !refused.ok && refused.text.startsWith('Terminals of Ikarus that still run: 1.') && alive(ours.pid) && Boolean(await ready(who, 'ikarus')), refused.text)
    ours.type('exit')
    await until(() => !alive(ours.pid), 15)
    const data = `${who.home}/.config/${brand.innerName}`
    const gone = await until(() => { const one = onboard(who, 'service-off'); return one.ok && one }, 20, 1000)
    const left = groups(who).filter((one) => one.line.includes(`/${OURS}/`))
    check('taken away, no program and no process stays and the data does', Boolean(gone) && !fs.existsSync(`${who.home}/${OURS}`) && left.length === 0 && fs.existsSync(data), `${gone?.text} ${some(left)}`)
    check('taken away again changes nothing', onboard(who, 'service-off').text === 'no service is set up, nothing changed')
    check('files outside of both apps are as before', others(who).replace(/.*work\/demo\/after\n/, '') === before)
    check('Orca and its terminal never stopped', main(who, 'orca') === orca && alive(theirs.pid))
  },

  /** An agent that works in a chat, without a terminal, is not ended without a word. */
  async chats() {
    const who = await commanded()
    await setUp(who)
    const [HANG, END] = ['hang on', 'systemctl --user stop ikarus.slice']
    // Without the words of a chat it is the server that asks the program for its version, a moment after each start.
    const agents = () => groups(who).filter((one) => one.line.startsWith(`node ${who.home}/bin/claude`) && one.line.includes('stream-json')).length
    const state = () => `${main(who)} ${agents()} ${as(who, ['sh', '-c', `find ${OURS} .config/systemd -printf '%p %T@ %l\\n' | grep -v '/versions ' | sort`]).stdout}`
    /** A refusal says which chat, what to do and what gets lost, and it changes nothing. */
    const refuses = (name, args, words) => {
      const before = state()
      const answer = onboard(who, ...args)
      const after = state()
      check(name, !answer.ok && words.every((word) => answer.text.includes(word)) && answer.text.endsWith('Nothing was changed.') && after === before, `${answer.text}\nbefore: ${before}\nafter: ${after}`)
    }
    const next = changed('ikarus', `next-${who.name}`, [[SERVER, ' does not listen for other computers, because ', ' does not listen for other computers now, because ']])

    await chat(who, 'short')
    await until(() => chats(who).every((one) => one.state === 'done'), 20)
    // Right after its start the server knows none of the agents that go on beside it.
    const unknown = spawn('systemd-run', ['--user', '--scope', '--quiet', '--unit=orca_provider_unknown', '--slice=ikarus-ptys_unknown.slice', 'sleep', '600'], { ...own(who), stdio: 'ignore' })
    if (!(await until(() => show(who, 'orca_provider_unknown.scope', 'ActiveState') === 'active', 20))) broken('the unknown agent does not run')
    refuses('it is not taken away while an agent runs that the server does not know', ['service-off'], ['does not say whether', END])
    unknown.kill('SIGKILL')
    await until(() => show(who, 'orca_provider_unknown.scope', 'ActiveState') !== 'active', 20)

    const slow = await chat(who, 'slow work')
    refuses('it is not taken away while an agent works in a chat', ['service-off'], ['"slow work" in demo', END, 'is lost'])
    check('an agent that is done does not count', !onboard(who, 'service-off').text.includes('"short"'))
    check('without a package nothing is ended, so nothing is refused', onboard(who, 'service').text.startsWith('ok, nothing changed') && alive(slow))
    const update = onboard(who, ...from(next))
    check('an update goes on, and so does an agent beside the server', update.ok && update.text.startsWith('program updated') && alive(slow), update.text)
    // What follows needs both versions.
    if (!update.ok) return
    check('its work comes to its end', Boolean(await until(() => fs.readFileSync(`${who.home}/chat-seen`, 'utf8').includes(`${slow} ended`), 30)) && Boolean(await until(() => chats(who).every((one) => one.state === 'done'), 10)), JSON.stringify(chats(who)))

    await chat(who, 'may I')
    refuses('it is not taken away while an agent waits for a permission', ['service-off'], ['"may I" in demo'])
    await chat(who, HANG)
    systemctl(who, 'kill', '--signal=STOP', UNIT.ikarus)
    refuses('it is not taken away while the server does not answer', ['service-off'], ['does not say whether', END])
    refuses('no update while the server does not answer', from(PACKAGES.ikarus), ['does not say whether', `systemctl --user stop ${UNIT.ikarus}`])
    systemctl(who, 'kill', '--signal=CONT', UNIT.ikarus)
    await ready(who, 'ikarus')

    // The server stops an agent that has not answered yet, although it runs beside the server.
    fs.writeFileSync(`${who.home}/chat-mute`, '')
    const count = agents()
    cli(who, 'ikarus', 'agent', 'launch', '--agent', 'claude', '--surface', 'chat', '--worktree', `path:${who.home}/work/demo`, '--prompt', 'just starting')
    if (!(await until(() => agents() > count, 20))) broken(`no agent is starting: ${agents()}`)
    refuses('no update while it would end an agent that is starting', from(PACKAGES.ikarus), ['"just starting" in demo', `systemctl --user stop ${UNIT.ikarus}`, 'is lost'])
    systemctl(who, 'stop', UNIT.ikarus)
    refuses('it is not taken away while agents run on without the server', ['service-off'], ['still run', END])
    const again = onboard(who, ...from(PACKAGES.ikarus))
    check('after the advice the update works', again.ok && again.text.startsWith('program updated'), again.text)
    // For a moment the server lists its agents not at all or as done.
    systemctl(who, 'restart', UNIT.ikarus)
    refuses('right after a start the chats have their names again', ['service-off'], [`"${HANG}" in demo`, END])
    systemctl(who, 'stop', SLICE)
    const off = onboard(who, 'service-off')
    check('after the advice it is taken away and no agent is left', off.ok && off.text.startsWith('service and program taken away') && agents() === 0, `${off.text} ${agents()}`)
  },

  /** An agent that the server had to start in its own group ends with an update, so the update waits for it. */
  async 'chats-inside'() {
    const who = await commanded()
    await setUp(who, changed('ikarus', `inside-${who.name}`, [NO_RELAY, ...(plant.inside ?? [])]))
    const pid = await chat(who, 'hang on')
    const group = groups(who).find((one) => one.pid === pid).group
    if (!group.endsWith(`/${UNIT.ikarus}`)) broken(`the agent lies in ${group}`)
    const before = main(who)
    const update = onboard(who, ...from(PACKAGES.ikarus))
    check('no update while it would end an agent in the group of the server', !update.ok && update.text.includes('"hang on" in demo') && update.text.endsWith('Nothing was changed.') && alive(pid) && main(who) === before && fs.readdirSync(`${who.home}/${OURS}/versions`).length === 1, update.text)
    systemctl(who, 'stop', UNIT.ikarus)
    const again = onboard(who, ...from(PACKAGES.ikarus))
    check('after the advice the update works', again.ok && again.text.startsWith('program updated'), again.text)
    await chat(who, 'short')
    await until(() => chats(who).every((one) => one.state === 'done'), 20)
    const off = onboard(who, 'service-off')
    check('with only an agent that is done it is taken away', off.ok && off.text.startsWith('service and program taken away'), off.text)
  },

  /** A computer with 2 GB. */
  async tiny() {
    const who = await commanded()
    const limit = `${who.home}/.config/systemd/user/${SLICE}`
    const before = others(who)
    const refused = onboard(who, ...from(PACKAGES.ikarus))
    check('with 2 GB one sentence says so and nothing is written', !refused.ok && refused.text === 'This computer has 2.1 GB of memory and the server with one agent needs at least 2.7 GB. Nothing was changed.' && others(who) === before && !fs.existsSync(`${who.home}/${OURS}`) && !fs.existsSync(limit), refused.text)
    const own = '[Slice]\nMemoryMax=1300M\n'
    as(who, ['sh', '-c', `printf '${own}' > ${limit}`])
    const kept = onboard(who, ...from(PACKAGES.ikarus))
    check('with a limit that a person wrote it is set up all the same', kept.ok && kept.text.startsWith('program set up, service started, limit 1.4 GB') && fs.readFileSync(limit, 'utf8') === own, kept.text)
  },

  /** A computer with 3 GB. */
  async small() {
    const who = await commanded()
    const limit = `${who.home}/.config/systemd/user/${SLICE}`
    const made = await setUp(who)
    const folder = `/sys/fs/cgroup/user.slice/user-${who.uid}.slice/user@${who.uid}.service/${SLICE}`
    const stopped = () => Number(/^oom_kill (\d+)/m.exec(fs.readFileSync(`${folder}/memory.events`, 'utf8'))[1])
    const server = main(who)
    // The highest that real agents took here was 340 MB.
    fs.writeFileSync(`${who.home}/chat-size`, '340')
    const pid = await chat(who, 'hang on', false)
    await wait(3000)
    check('with 3 GB the server and one agent have room', Boolean(pid) && alive(pid) && main(who) === server && stopped() === 0, `${made.text}, ${stopped()} stopped`)
    fs.writeFileSync(`${who.home}/chat-size`, '900')
    cli(who, 'ikarus', 'agent', 'launch', '--agent', 'claude', '--surface', 'chat', '--worktree', `path:${who.home}/work/demo`, '--prompt', 'too much')
    const hit = await until(() => stopped() > 0, 30)
    await wait(2000)
    check('above the limit an agent ends and the server goes on', Boolean(hit) && main(who) === server && show(who, UNIT.ikarus, 'NRestarts') === '0' && Boolean(await ready(who, 'ikarus')), `${stopped()} stopped`)
    const stock = fs.readFileSync(limit, 'utf8')
    fs.writeFileSync(limit, stock.replace(/^MemoryMax=.*$/m, 'MemoryMax=25%'))
    const repaired = onboard(who, 'service')
    check('the limit of an older version is made larger', repaired.ok && repaired.text.startsWith('memory limit written, limit 1.6 GB') && fs.readFileSync(limit, 'utf8') === stock && main(who) === server, repaired.text)
    const own = stock.replace(/^MemoryMax=.*$/m, 'MemoryMax=1300M')
    fs.writeFileSync(limit, own)
    const kept = onboard(who, 'service')
    check('a limit that a person changed stays', kept.ok && kept.text.startsWith('ok, nothing changed, limit 1.4 GB') && fs.readFileSync(limit, 'utf8') === own, kept.text)
  },

  /** What a person wrote into the file of the service is never lost, and a wrong file or a missing program gets a sentence. */
  async changed() {
    const who = await commanded()
    await setUp(who)
    const unit = `${who.home}/.config/systemd/user/${UNIT.ikarus}`
    const stock = fs.readFileSync(unit, 'utf8')
    const state = () => `${main(who)} ${show(who, UNIT.ikarus, 'ActiveState')} ${as(who, ['sh', '-c', `find ${OURS} .config/systemd -printf '%p %T@ %l\\n' | sort`]).stdout}`
    const next = changed('ikarus', `next-${who.name}`, [[SERVER, ' does not listen for other computers, because ', ' does not listen for other computers now, because ']])
    const ways = { 'one more line': `${stock}TasksMax=99\n`, 'another first line': stock.replace(/^.*\n/, '# mine\n'), 'an empty file': '' }
    for (const [name, text] of Object.entries(ways)) {
      fs.writeFileSync(unit, text)
      const before = state()
      for (const [what, args] of [['taken away', ['service-off']], ['updated', from(next)], ['looked after', ['service']]]) {
        const answer = onboard(who, ...args)
        check(`${name}: nothing is ${what} and the command names the file`, !answer.ok && answer.text.startsWith(`You changed ${unit}.`) && answer.text.includes('below the heading of its part such as [Service]') && state() === before && fs.readFileSync(unit, 'utf8') === text, answer.text)
      }
    }
    const own = `${unit}.d/override.conf`
    as(who, ['sh', '-c', `mkdir -p ${unit}.d && printf '[Service]\\nTasksMax=99\\n' > ${own} && rm ${unit}`])
    const moved = onboard(who, 'service')
    check('after the advice the command works and the own line holds', moved.ok && fs.readFileSync(unit, 'utf8') === stock && show(who, UNIT.ikarus, 'TasksMax') === '99', moved.text)
    const body = `${stock.slice(stock.indexOf('\n') + 1)}# an older text\n`
    fs.writeFileSync(unit, `${stock.slice(0, stock.indexOf('sha256='))}sha256=${createHash('sha256').update(body).digest('hex')}\n${body}`)
    const older = onboard(who, 'service')
    check('a file of an older version does not count as changed', older.ok && fs.readFileSync(unit, 'utf8') === stock, older.text)
    const wrong = `${who.home}/wrong.tar.gz`
    as(who, ['tar', '-czf', wrong, '-C', who.home, '.config/systemd'])
    const settled = state().replace(/.*\/versions .*\n/, '')
    const refused = onboard(who, ...from(wrong))
    check('an archive that is no package is named so', !refused.ok && refused.text.startsWith('The file is no package of the server. Nothing was changed.') && state().replace(/.*\/versions .*\n/, '') === settled, refused.text)
    const losses = { 'its start program': `${OURS}/current/bin/orca-ide`, 'its whole folder': OURS }
    for (const [name, lost] of Object.entries(losses)) {
      as(who, ['rm', '-r', `${who.home}/${lost}`])
      const gone = onboard(who, 'service-off')
      check(`without ${name} the service stays and the command says what to do`, !gone.ok && gone.text.includes('Set it up again with ikarus onboard --step service --from FILE') && fs.existsSync(unit) && main(who) !== '0', gone.text)
      const back = onboard(who, ...from(PACKAGES.ikarus))
      const off = onboard(who, 'service-off')
      check(`without ${name}, set up again it can be taken away and the own settings stay`, back.ok && off.ok && !fs.existsSync(unit) && fs.existsSync(own), `${back.text} | ${off.text}`)
      await setUp(who)
    }
    const good = fs.readFileSync(own, 'utf8')
    fs.writeFileSync(own, '[Service]\nExecStart=/bin/true\n')
    const [hidden, running] = [onboard(who, 'service'), main(who)]
    check('own lines that systemd refuses are named while the server still runs', !hidden.ok && hidden.text.startsWith(`systemd refuses your lines in ${unit}.d`) && running !== '0', hidden.text)
    fs.writeFileSync(own, good)
    const ends = {
      'a person deleted the file': `rm ${unit}`,
      'a person deleted the file, and systemd looked again': `rm ${unit}; systemctl --user daemon-reload`,
      'a person deleted the file and the program': `rm -r ${unit} ${OURS}; systemctl --user daemon-reload`,
      'systemd may not read the own settings': `chmod 000 ${own}; systemctl --user daemon-reload`,
      'systemd may not read the folder of the own settings': `chmod 000 ${unit}.d; systemctl --user daemon-reload`
    }
    for (const [name, way] of Object.entries(ends)) {
      await setUp(who)
      as(who, ['sh', '-c', way])
      const last = onboard(who, 'service-off')
      const links = as(who, ['sh', '-c', `find .config/systemd -name '${UNIT.ikarus}'`]).stdout.trim()
      const left = groups(who).filter((one) => one.line.includes(`/${OURS}/`))
      check(`${name}: taken away, nothing of the service is left or runs`, last.ok && last.text.startsWith('service and program taken away') && main(who) === '0' && left.length === 0 && links === '' && !fs.existsSync(`${who.home}/${OURS}`) && fs.readFileSync(own, 'utf8') === good, `${last.text} ${links} ${some(left)}`)
      as(who, ['sh', '-c', `chmod 755 ${unit}.d; chmod 644 ${own}`])
    }
    for (const [name, way] of Object.entries({ 'the file': `rm ${unit}`, 'the file and the program': `rm -r ${unit} ${OURS}` })) {
      await setUp(who)
      fs.writeFileSync(own, '[Unit]\nStartLimitIntervalSec=0\n[Service]\nExecStartPre=/bin/false\nRestart=always\nRestartSec=3\n')
      as(who, ['sh', '-c', `systemctl --user daemon-reload; systemctl --user restart ${UNIT.ikarus}; ${way}`])
      const state = () => show(who, UNIT.ikarus, 'ActiveState')
      if (!(await until(() => state() === 'activating', 20))) broken(`the service does not try again: ${state()}`)
      const last = onboard(who, 'service-off')
      const still = await until(() => state() === 'activating', 8)
      check(`a person deleted ${name} of a service that keeps failing: taken away, it does not try again`, last.ok && last.text.startsWith('service and program taken away') && !still, `${last.text} ${state()}`)
      fs.writeFileSync(own, good)
    }
  },

  /** A taken port is named in one sentence, no other one is taken, and the service comes to it later. */
  async port() {
    const who = await commanded()
    const thief = spawn('python3', ['-c', `import socket, time\ns = socket.socket()\ns.bind(('${who.address}', ${PORT.ikarus}))\ns.listen()\ntime.sleep(600)`])
    await wait(1000)
    const made = await setUp(who)
    const said = `Ikarus does not listen for other computers, because another program uses port ${PORT.ikarus} on ${who.address}, and it tries again every 5 seconds.`
    check('the command names the taken port in one sentence', made.text.split('\n').filter((line) => line.trim() === said).length === 1, made.text)
    // By the number of the account, because the container does not show whose process it is.
    const open = () => execFileSync('ss', ['-ltneH'], { encoding: 'utf8' }).split('\n').filter((line) => line.includes(` uid:${who.uid} `)).map((line) => line.split(/\s+/)[3])
    if (!open().length) broken('no port of this account is seen')
    check('it takes no other port for other computers', open().every((place) => place.startsWith('127.0.0.1:') && !place.endsWith(`:${PORT.ikarus}`)), open().join())
    thief.kill('SIGKILL')
    check('it takes its port as soon as that is free', Boolean(await until(() => open().includes(`${who.address}:${PORT.ikarus}`), 20)), open().join())
    check('the command says nothing about it any more', !onboard(who, 'service').text.includes('does not listen'))
  },

  /** Whatever ends the server, it comes back and the terminal never notices. */
  async restart() {
    const who = await commanded()
    await setUp(who)
    const term = await terminal(who, 'ikarus', 'pid-ikarus')
    const wanted = shape(who)
    const ways = {
      'its main process is killed': () => systemctl(who, 'kill', '--signal=KILL', '--kill-whom=main', UNIT.ikarus),
      'the whole service is killed': () => shoot(who),
      'it is restarted': () => systemctl(who, 'restart', UNIT.ikarus)
    }
    for (const [name, way] of Object.entries(ways)) {
      const before = main(who)
      way()
      await until(() => !['0', before].includes(main(who)), 60)
      const fault = await same(who, wanted)
      check(`${name}: it is back and nothing is there twice`, fault === '' && main(who) !== before, fault)
      const file = `after-${Object.keys(ways).indexOf(name)}`
      term.type(`echo $$ > ${file}`)
      const pid = await until(() => fs.existsSync(`${who.home}/work/demo/${file}`) && Number(fs.readFileSync(`${who.home}/work/demo/${file}`, 'utf8')), 15)
      check(`${name}: the same terminal takes text`, pid === term.pid, `${term.pid} became ${pid}`)
    }
    const failed = await until(() => show(who, UNIT.ikarus, 'Result') === 'start-limit-hit' || (systemctl(who, 'restart', UNIT.ikarus), false), 60, 100)
    if (!failed) broken('systemd never refused a start')
    const again = onboard(who, 'service')
    const fault = await same(who, wanted)
    check('after too many faults the command brings it back', again.ok && fault === '' && alive(term.pid), `${again.text} ${fault}`)
  },

  /** A real login over SSH ends. With lingering the service goes on, without it the command says what to do. */
  async signout() {
    const who = await commanded()
    await setUp(who)
    const key = `${who.home}/key`
    as(who, ['sh', '-c', `ssh-keygen -q -t ed25519 -N '' -f ${key} && mkdir -p -m 700 .ssh && cp ${key}.pub .ssh/authorized_keys && chmod 600 .ssh/authorized_keys`])
    execFileSync('ssh-keygen', ['-A'])
    const sessions = () => execFileSync('loginctl', ['list-sessions', '--no-legend'], { encoding: 'utf8' }).split('\n').filter((line) => line.includes(` ${who.name} `) && !line.includes('manager')).length
    const login = async () => {
      const child = spawn('ssh', ['-tt', '-i', key, '-o', 'StrictHostKeyChecking=no', '-o', 'UserKnownHostsFile=/dev/null', `${who.name}@127.0.0.1`, 'sleep 600'], { stdio: 'ignore' })
      if (!(await until(() => sessions() === 1, 20))) broken('there is no login session')
      return async () => {
        child.kill('SIGKILL')
        if (!(await until(() => sessions() === 0, 20))) broken('the login session does not end')
      }
    }
    const before = main(who)
    const out = await login()
    await out()
    await wait(15000)
    check('signed out, the service goes on', main(who) === before && Boolean(await ready(who, 'ikarus')))
    const end = await login()
    spawnSync('loginctl', ['disable-linger', who.name])
    const warned = onboard(who, 'service')
    check('without lingering the command names the line to type', warned.ok && warned.text.includes('sudo loginctl enable-linger "$USER"'), warned.text)
    check('the command changes no lingering', !fs.existsSync(`/var/lib/systemd/linger/${who.name}`))
    await end()
    check('control: without lingering the sign-out ends the service', Boolean(await until(() => !alive(before), 30)))
  },

  /** First half, then run.sh starts the container again, then the second half. */
  async reboot() {
    const who = await commanded()
    await install(who, 'orca')
    await setUp(who)
    await terminal(who, 'ikarus', 'pid-ikarus')
    fs.writeFileSync('/var/lib/before-reboot.json', JSON.stringify({ who, shape: shape(who), boot: boots() }))
    check('both servers run before the restart of the computer', main(who) !== '0' && main(who, 'orca') !== '0')
  },
  async rebooted() {
    const { who, shape: wanted, boot } = JSON.parse(fs.readFileSync('/var/lib/before-reboot.json', 'utf8'))
    if (boots() === boot) broken('the computer did not start again')
    if (!(await until(() => fs.existsSync(`/run/user/${who.uid}/bus`), 60))) broken('the account has no manager of its own')
    await ready(who, 'ikarus')
    // A helper for terminals comes with the first terminal.
    await terminal(who, 'ikarus', 'pid-rebooted')
    const fault = await same(who, wanted)
    check('the service is back by itself, whole and once', fault === '' && main(who) !== '0' && show(who, UNIT.ikarus, 'NRestarts') === '0', `${fault} restarts ${show(who, UNIT.ikarus, 'NRestarts')}`)
    check('the command finds nothing to do and the limit holds', /^ok, nothing changed, limit [\d.]+ GB/.test(onboard(who, 'service').text), onboard(who, 'service').text)
    check('Orca is back too', Boolean(await ready(who, 'orca')))
  },

  ...Object.fromEntries(['all', 'main'].flatMap((whom) => kills(whom))),
  /** The command and the service die in the middle of an update, then the same command runs again. */
  async 'killed-update'() {
    const builds = {}
    let turn = 0
    const helper = 'the new helper of the terminals is there'
    const moved = 'the terminals have moved to the new helper'
    // A new helper without a terminal ends by itself after two minutes.
    await killed(async (who, moment, when) => {
      builds.next ??= changed('ikarus', `next-${who.name}`, [[SERVER, ' does not listen for other computers, because ', ' does not listen for other computers now, because '], ...(plant.next ?? [])])
      const place = `${who.home}/.config/${brand.innerName}/daemon`
      const lies = (word) => fs.readdirSync(place).some((name) => name.startsWith('.ho-') && name.includes(word))
      const group = `/sys/fs/cgroup${show(who, UNIT.ikarus, 'ControlGroup')}/cgroup.procs`
      const helpers = () => groups(who).filter((one) => one.line.includes('/daemon-entry.js --')).length
      const healthy = shape(who)
      let file
      // The second moment is short, so a busy computer may need more than one update to meet it.
      for (let go = 0, met = false; !met; go++) {
        if (go === 8) broken(`no kill came when ${moment}`)
        file = [builds.next, PACKAGES.ikarus][turn++ % 2]
        for (const name of fs.readdirSync(place).filter((name) => name.startsWith('.ho-'))) fs.rmSync(`${place}/${name}`)
        const child = spawn('ikarus', ['onboard', '--step', ...from(file)], { ...own(who), detached: true, stdio: 'ignore' })
        const ended = new Promise((done) => child.on('exit', (code, signal) => done(signal)))
        const stop = () => { try { process.kill(-child.pid, 'SIGKILL') } catch {} }
        if (typeof moment === 'number') {
          await wait(moment)
          stop()
          check(`${when}, the command was in the middle`, (await ended) === 'SIGKILL')
          shoot(who)
          break
        }
        const seen = (what) => { for (const end = Date.now() + 200; Date.now() < end;) if (what()) return true }
        if (!(await until(() => seen(() => lies(moment === moved ? '.ho-bundle-' : '.pid')), 90, 0))) broken(`no update moved a terminal, there is ${fs.readdirSync(place)}`)
        if (moment === moved) for (const end = Date.now() + 1000; lies('.ho-bundle-') && Date.now() < end;);
        for (const pid of fs.readFileSync(group, 'utf8').split('\n').filter(Boolean)) try { process.kill(Number(pid), 'SIGKILL') } catch {}
        stop()
        await ended
        await wait(500)
        // Its file stays only when the last step did not come.
        met = lies('.pid') && (moment !== moved || helpers() === 1)
        const fault = met ? '' : await same(who, healthy, 150)
        if (fault) broken(`the server did not come back: ${fault}`)
      }
      const next = onboard(who, ...from(file))
      const versions = fs.readdirSync(`${who.home}/${OURS}/versions`)
      check(`${when}, the same command ends well and leaves one version or the one of the helper`, next.ok && versions.includes(sha(file)) && versions.every((name) => !name.startsWith('.')), `${next.text} ${versions}`)
    }, [100, 700, 1500, 2500, 4000, helper, moved], 150)
  },

  /** Each command that agents used on Linux, asked by the agent of a made-up bot. Prints the table for the docs. */
  async commands() {
    const who = await commanded()
    await install(who, 'orca')
    await setUp(who)
    await terminal(who, 'ikarus', 'pid-ikarus')
    // The agent of the bot leaves its environment, so the words below come from the same place as its own.
    const agent = `${who.home}/bin/claude`
    const begins = "fs.writeFileSync(file('seen', name), String(process.pid))"
    const text = fs.readFileSync(agent, 'utf8')
    if (!text.includes(begins)) broken('the stand-in agent looks different')
    fs.writeFileSync(agent, text.replace(begins, `fs.writeFileSync(file('seen/env.part'), JSON.stringify(process.env)); fs.renameSync(file('seen/env.part'), file('seen/env'))`))
    const link = (app) => cli(who, app, 'pair', '--address', who.address).result?.pairingUrl ?? broken(`${app} gives no link`)
    const asOwner = async (method, params) => {
      const answer = await owner(link('ikarus'), method, params)
      if (!answer.ok) broken(`the owner gets no answer to ${method}: ${JSON.stringify(answer.error)}`)
    }
    await asOwner('bots.create', { name: 'Helper', agent: 'claude' })
    await asOwner('aiVault.setSearchEnabled', { enabled: true })
    const seen = `${who.home}/seen/env`
    if (!(await until(() => fs.existsSync(seen), 60))) broken('the bot did not start its agent')
    who.agent = JSON.parse(fs.readFileSync(seen, 'utf8'))
    cli(who, 'ikarus', 'environment', 'add', '--name', 'second', '--pairing-code', link('orca'))
    const id = { demo: `${who.home}/work/demo`, other: `${who.home}/work/other`, plugin: `${who.home}/work/plugin`, agent: who.agent.ORCA_AGENT_SESSION_ID }
    as(who, ['cp', '-r', id.demo, id.other])
    cli(who, 'ikarus', 'plugin', 'create', id.plugin, '--template', 'hook', '--publisher', 'somebody')
    const answers = { 'repo add': ['setup', 'repo.id'], 'terminal create': ['terminal', 'terminal.handle'], 'orchestration run-create': ['run', 'runId'], 'orchestration ask': ['question', 'messageId'], 'automations create': ['automation', 'automation.id'], 'bot item add': ['item', 'item.number'] }
    const bot = who.agent
    let worker
    for (let at = 0; at < used(id).length; at++) {
      const [name, , missing] = used(id)[at]
      if (name === 'orchestration ask' && !plant.silent) {
        // A question comes from a worker, so the bot starts one.
        fs.rmSync(seen)
        const task = () => cli(who, 'ikarus', 'orchestration', 'task-create', '--spec', 'try', '--run', id.run).result?.taskId
        id.task = task()
        id.spare = task()
        cli(who, 'ikarus', 'orchestration', 'worker-start', '--task', id.task, '--agent', 'claude', '--worktree', `path:${id.demo}`)
        if (!(await until(() => fs.existsSync(seen), 60))) broken('the bot started no worker')
        worker = JSON.parse(fs.readFileSync(seen, 'utf8'))
      }
      if (plant.silent) systemctl(who, 'stop', UNIT.ikarus)
      who.agent = ['orchestration ask', 'orchestration send'].includes(name) ? worker : bot
      const answer = cli(who, 'ikarus', ...name.split(' '), ...used(id)[at][1].map(String))
      // Two commands also say so in a good answer.
      const quiet = answer.result?.runtime?.reachable === false ? 'the server does not answer' : answer.result?.kind === 'unavailable' ? answer.result.reason : ''
      const why = answer.error?.message ?? answer.error ?? quiet
      const refused = missing && missing[1] !== 'yes'
      check(missing ? `${name}, ${missing[2]}` : name, refused ? String(why).includes(missing[0]) : !why, `${why || 'it answers'}`)
      if (process.env.ANSWERS) console.log(`   ${JSON.stringify(answer.result ?? answer).slice(0, 300)}`)
      const [key, place] = answers[name] ?? []
      if (key) id[key] = place.split('.').reduce((part, step) => part?.[step], answer.result)
    }
  },

  /** The server says of each program on its computer whether it is ready. A server of Orca says nothing about them. */
  async programs() {
    const who = await world()
    const { cases: made } = JSON.parse(fs.readFileSync(new URL('../test/ready-cases.json', import.meta.url), 'utf8'))
    const states = ['signed-out', 'expired', 'ready']
    await Promise.all(['orca', 'ikarus'].map((app) => install(who, app)))
    const ask = async (app, params) => JSON.parse(await call(who, app, 'preflight.check', params)).result ?? {}
    const ids = [...new Set(made.map((one) => one.program))]
    for (const wanted of ['missing', ...states]) {
      const now = ids.map((id) => made.find((one) => one.program === id && one.state === wanted) ?? { program: id, script: null, state: 'missing' })
      for (const { program: id, script } of now) {
        fs.rmSync(`${who.home}/bin/${id}`, { force: true })
        if (script !== null) fs.writeFileSync(`${who.home}/bin/${id}`, `#!/bin/sh\n${script}\n`, { mode: 0o755 })
      }
      const { programs = [] } = await ask('ikarus', { programs: !plant.unasked })
      const told = (list) => list.map((one) => `${one.id ?? one.program} ${one.state}`).sort().join(', ')
      check(`each program that can be ${wanted} says so`, told(programs) === told(now), told(programs))
    }
    const quiet = await ask('ikarus', {})
    check('a caller that does not ask for the programs gets the old answer', quiet.git && !quiet.programs, JSON.stringify(quiet))
    const orca = await ask('orca', { programs: true })
    check('a server of Orca answers and names no state, so it is not known', orca.git && !orca.programs, JSON.stringify(orca))
  },

  /** An agent in a terminal of Ikarus works with the notes through the command, and the app reads them as files. */
  async notes() {
    const who = await commanded()
    await setUp(who)
    const notes = `${who.home}/notes`
    const git = { GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@example.invalid', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@example.invalid' }
    as(who, ['sh', '-c', `umask 077; mkdir -p .config/ikarus notes/_system notes/knowledge; printf '[paths]\\ncellar = "${notes}"\\n' > .config/ikarus/config.toml; printf '# Tea\\n\\nThe blue kettle boils in four minutes.\\n' > notes/knowledge/tea.md; git config --global user.name t; git config --global user.email t@example.invalid`])
    const begun = as(who, ['ikarus', 'mainframe', 'init'], 60000, git)
    if (begun.status !== 0) broken(`there is no history of notes: ${begun.stdout}${begun.stderr}`)
    const term = await terminal(who, 'ikarus', 'pid-ikarus')
    fs.writeFileSync(`${who.home}/work.sh`, `cd ~/notes\nikarus mainframe search kettle > ~/found 2>&1\nprintf '# Cups\\n\\nSix green cups stand on the shelf.\\n' > knowledge/cups.md\nikarus mainframe commit "Add the cups" -- knowledge/cups.md > ~/committed 2>&1; echo "exit $?" >> ~/committed\n`, { mode: 0o644 })
    term.type('sh ~/work.sh')
    const read = (file) => (fs.existsSync(`${who.home}/${file}`) ? fs.readFileSync(`${who.home}/${file}`, 'utf8') : '')
    await until(() => read('committed').includes('exit '), 60)
    check('an agent inside finds the note', /tea\.md.*blue kettle/.test(read('found')), read('found'))
    const log = as(who, ['ikarus', 'mainframe', 'log', '--', 'knowledge/cups.md']).stdout
    check('it writes one and saves it in the history', read('committed').includes('exit 0') && log.includes('Add the cups'), `${read('committed')} ${log}`)
    cli(who, 'ikarus', 'repo', 'add', '--path', notes, '--kind', 'folder')
    const file = await call(who, 'ikarus', 'files.read', { worktree: `path:${notes}`, relativePath: 'knowledge/cups.md' })
    check('the app reads it', file.includes('Six green cups stand on the shelf.'), file.slice(0, 300))
    const state = as(who, ['ikarus', 'mainframe', 'status', '--porcelain']).stdout
    check('the app changes nothing in the notes', state.trim() === '', state)
  },

  /** Whatever Ikarus starts lies below its one group, and nothing of Orca does. */
  async groups() {
    const who = await world()
    await Promise.all([install(who, 'orca'), install(who, 'ikarus')])
    const [theirs, ours] = [await terminal(who, 'orca', 'pid-orca'), await terminal(who, 'ikarus', 'pid-ikarus')]
    ours.type('sleep 600 &')
    await wait(1000)
    const all = groups(who)
    const of = (app, pid) => [...new Set([...all.filter((one) => one.line.includes(`/programs/${app}/`)), ...family(all, pid)])]
    const [orca, ikarus] = [of('orca', theirs.pid), of('ikarus', ours.pid)]
    if (orca.length < 4 || ikarus.length < 4) broken(`only ${orca.length} and ${ikarus.length} processes found`)
    const outside = ikarus.filter((one) => !one.group.startsWith(`${SLICE}/`))
    check('every process of Ikarus lies below its group', outside.length === 0, some(outside))
    const inside = orca.filter((one) => one.group.startsWith(`${SLICE}/`))
    check('no process of Orca lies there', inside.length === 0, some(inside))
    const titles = ['orca', 'ikarus'].map((app) => show(who, UNIT[app], 'Description'))
    check('a list of services tells both servers apart', titles[1] === `${brand.name} server` && titles[0] !== titles[1], titles.join(' and '))
    const [owner] = fs.readFileSync(`${who.home}/.config/systemd/user/${UNIT.ikarus}`, 'utf8').split('\n')
    check('the file of the service names its owner', owner.startsWith(`# Managed by ${brand.name} (${UNIT.ikarus}) `), owner)
    const made = JSON.parse(fs.readFileSync('/srv/source.json', 'utf8'))
    const log = as(who, ['journalctl', '--user', '-q', '-o', 'cat', '-u', UNIT.ikarus]).stdout
    const said = [`Made from Orca ${made.release}, tree ${made.tree.slice(0, 12)}`, `Commit ${made.commit.slice(0, 12)}, changes ${made.changes.slice(0, 12)}`]
    check('the log of the server says what it was made of', said.every((line) => log.includes(line)))
    const shell = all.find((one) => one.pid === ours.pid)
    check('the terminal has a group of its own, not the one of the service', /^ikarus\.slice\/ikarus-ptys_\w+\.slice\/orca_pty_\w+\.scope$/.test(shell.group), shell.group)
    check('a terminal is stopped before the server', shell.worth >= 900 && all.filter((one) => one.line.includes('/programs/ikarus/')).every((one) => one.worth < 900 || family(all, ours.pid).includes(one)), String(shell.worth))
  },

  /** At the limit the greedy ones end. The server, Orca and every other program of the account go on. */
  async memory() {
    const who = await world()
    const limit = (size) => {
      fs.mkdirSync(`${who.home}/.config/systemd/user`, { recursive: true })
      fs.writeFileSync(`${who.home}/.config/systemd/user/${SLICE}`, `[Slice]\nMemoryMax=${size}\nMemorySwapMax=0\n`)
      execFileSync('chown', ['-R', `${who.name}:`, `${who.home}/.config`])
      systemctl(who, 'daemon-reload')
      if (plant.also) systemctl(who, ...plant.also)
    }
    limit(plant.first ?? 'infinity')
    as(who, ['systemd-run', '--user', '--unit=other', ...(plant.other ?? []), 'sleep', '600'])
    await Promise.all([install(who, 'orca'), install(who, 'ikarus')])
    const theirs = await terminal(who, 'orca', 'pid-orca')
    const ours = await terminal(who, 'ikarus', 'pid-ikarus')
    const greedy = await terminal(who, 'ikarus', 'pid-greedy')
    const servers = () => Object.fromEntries(['orca', 'ikarus'].map((app) => [app, groups(who).filter((one) => one.group.endsWith(`/${UNIT[app]}`) && one.line.includes(`/programs/${app}/`)).map((one) => one.pid).join()]))
    const first = { ...servers(), other: show(who, 'other.service', 'MainPID') }
    const folder = `/sys/fs/cgroup/user.slice/user-${who.uid}.slice/user@${who.uid}.service/${SLICE}`
    const stopped = () => Number(/^oom_kill (\d+)/m.exec(fs.readFileSync(`${folder}/memory.events`, 'utf8'))[1])
    /** So many programs take so many MB each, hold them for three seconds and then leave a file. */
    const eat = (name, programs, size) => {
      fs.writeFileSync(`${who.home}/${name}.py`, `import time\nheld = [b'x' * 1000000 for _ in range(${size})]\ntime.sleep(3)\nopen('${who.home}/${name}-full-%d' % __import__('os').getpid(), 'w')\n`, { mode: 0o644 })
      greedy.type(`for i in $(seq ${programs}); do python3 ${who.home}/${name}.py & done; wait; touch ${who.home}/${name}-over`)
      return until(() => fs.existsSync(`${who.home}/${name}-over`), 40)
    }
    const full = (name) => fs.readdirSync(who.home).filter((file) => file.startsWith(`${name}-full-`)).length

    await eat('free', 1, 3000)
    check('without a limit the same program takes what it wants', full('free') === 1 && stopped() === 0, `${full('free')} full, ${stopped()} stopped`)
    const used = Number(fs.readFileSync(`${folder}/memory.current`, 'utf8'))
    // A quarter of a small computer with 4 GB, and the server takes half of it. Each one of the many is far smaller.
    const gigabytes = plant.limit ?? 1
    limit(`${gigabytes}G`)
    if (show(who, SLICE, 'MemoryMax') !== String(gigabytes * 1024 ** 3)) broken('the limit did not arrive')
    check('a new limit holds at once and no terminal ends', ours.type('echo here > here').ok && Boolean(await until(() => fs.existsSync(`${who.home}/work/demo/here`), 10)))
    for (const [name, programs, size] of [['one', 1, 3000], ['many', 32, 90]]) {
      const before = stopped()
      if (!(await eat(name, programs, size))) check(`${name}: its terminal goes on`, false)
      const now = { ...servers(), other: show(who, 'other.service', 'MainPID') }
      check(`${name}: the system stopped some of them`, stopped() > before && full(name) < programs, `${stopped() - before} stopped, ${full(name)} of ${programs} full, ${Math.round(used / 1e6)} MB before`)
      for (const app of ['ikarus', 'orca', 'other']) check(`${name}: ${app} goes on with the same processes`, now[app] === first[app] && first[app] !== '', `${first[app]} became ${now[app]}`)
      check(`${name}: the other terminals go on`, [ours, theirs, greedy].every((one) => fs.existsSync(`/proc/${one.pid}`)))
    }
    // This agent has no terminal and lies in the group of the service itself.
    fs.writeFileSync(`${who.home}/bin/claude`, `#!/bin/sh\n[ "$1" = --version ] && echo 2.1.300 && exit\ntouch ${who.home}/agent-ran\nexec python3 ${who.home}/one.py\n`)
    if (!(await ready(who, 'ikarus'))) broken('the server did not come back')
    // The entry that systemd writes when it has seen the kill and decided about the service. A fixed time is too short on a busy computer.
    const seen = () => as(who, ['journalctl', '--user', '-q', '-o', 'cat', 'MESSAGE_ID=fe6faa94e7774663a0da52717891d8ef', `USER_UNIT=${UNIT.ikarus}`]).stdout.split('\n').length
    const state = () => ['ActiveState', 'InvocationID'].map((name) => show(who, UNIT.ikarus, name)).join(' ')
    const [before, serving, known, running] = [stopped(), servers().ikarus, seen(), state()]
    as(who, ['sh', '-c', 'cd work/demo && echo a > a && git add a'])
    await call(who, 'ikarus', 'git.generateCommitMessage', { worktree: `path:${who.home}/work/demo`, sourceControlAiResolvedParams: { agentId: 'claude', model: 'haiku' }, defaultTuiAgent: 'claude' })
    if (!fs.existsSync(`${who.home}/agent-ran`)) broken('the server did not run the agent')
    const noticed = await until(() => stopped() > before && seen() > known, 30)
    const [now, after] = [state(), servers().ikarus]
    check('an agent inside the service is stopped and the service goes on', Boolean(noticed) && now === running && now.startsWith('active ') && after === serving, `${noticed ? '' : 'nothing was stopped, '}${running} became ${now}, ${serving} became ${after}`)
  }
}

if (!Object.hasOwn(cases, CASE)) broken(`no case has this name, there are ${Object.keys(cases).join(', ')}`)
await cases[CASE]()
console.log(red ? `${red} checks are red` : 'all green')
process.exitCode = red ? 1 : 0
