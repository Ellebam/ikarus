// Runs the built server as a service in a closed container with systemd, as root: node fork/linux/service.mjs groups|memory
// Expects the packages /srv/packages/orca.tar.gz and ikarus.tar.gz. Orca runs beside it as a service of the same account.
import { execFileSync, spawnSync } from 'node:child_process'
import fs from 'node:fs'
import { connect } from 'node:net'
import path from 'node:path'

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
  execFileSync('useradd', ['-m', '-s', '/bin/bash', name])
  const uid = Number(execFileSync('id', ['-u', name], { encoding: 'utf8' }))
  const who = { name, uid, home: `/home/${name}` }
  execFileSync('loginctl', ['enable-linger', name])
  return who
}
function as(who, command, timeout = 60000) {
  return spawnSync(command[0], command.slice(1), {
    uid: who.uid, gid: who.uid, cwd: who.home, encoding: 'utf8', timeout,
    env: { HOME: who.home, USER: who.name, LOGNAME: who.name, SHELL: '/bin/bash', LANG: 'C.UTF-8', PATH: `${who.home}/bin:/usr/local/bin:/usr/bin:/bin`, XDG_RUNTIME_DIR: `/run/user/${who.uid}` }
  })
}
const systemctl = (who, ...args) => as(who, ['systemctl', '--user', ...args])
const show = (who, unit, property) => systemctl(who, 'show', '--value', `--property=${property}`, unit).stdout.trim()
const program = (who, app) => `${who.home}/programs/${app}/bin/orca-ide`
function cli(who, app, ...args) {
  const answer = as(who, [program(who, app), ...args, '--json'])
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

const cases = {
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
