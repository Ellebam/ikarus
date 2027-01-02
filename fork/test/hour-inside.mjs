// One step of the hour inside one closed computer, as root: node hour-inside.mjs <step> [json]. Started by hour.mjs, which stands outside.
// The last line it writes is the answer, as JSON.
import { spawn, spawnSync } from 'node:child_process'
import { createHash, randomUUID } from 'node:crypto'
import dgram from 'node:dgram'
import fs from 'node:fs'
import path from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { callIsOff } from '../own/src/shared/ikarus/keep-calls-home.ts'
import { HERE, IKARUS, ORCA, RUN, account, as, environment, inWindow, judge, lines, orcaWithHooks, sockets, wait } from './rehearsal.mjs'
import { askedIn, owner, traced } from './watch.mjs'

const STORE = `/var/hour/${RUN}`
const APPS = { orca: ORCA, ikarus: IKARUS }
const DOOR = 9400 + RUN
const SCREEN = `:${300 + RUN}`
const NAMES = '/var/hour/names.jsonl'
// The notes and their history belong to the user, and only the two commands that an agent calls write there.
const NOTES = /\/(ikarus|tee)$/
const person = () => JSON.parse(fs.readFileSync(`${STORE}/who.json`, 'utf8'))
const watched = () => [...traced(`${STORE}/logs/trace-${randomUUID()}`).map((word) => (word.startsWith('trace=') ? `${word},connect,sendto,sendmmsg` : word))]
const program = (app, kind) => (kind === 'window' ? path.join(APPS[app].app, 'resources/bin/orca-ide') : path.join(APPS[app].server, 'bin/orca-ide'))

/** Each process of this person that belongs to one of the two apps, by its program or by the app that gave it its terminal. */
function processes(who, app) {
  const places = { orca: ['/opt/Orca/', '/srv/orca/'], ikarus: [`${IKARUS.app}/`, `${IKARUS.server}/`] }
  const found = []
  for (const pid of spawnSync('pgrep', ['-u', who.name], { encoding: 'utf8' }).stdout.split('\n').filter(Boolean)) {
    const read = (look) => { try { return look() } catch { return undefined } }
    const line = read(() => fs.readFileSync(`/proc/${pid}/cmdline`, 'utf8').replaceAll('\0', ' ').trim())
    // A window closes its program against a look, also for root here. Its line still names it, and one that stays unknown counts as ours.
    const file = read(() => fs.readlinkSync(`/proc/${pid}/exe`)) ?? line?.split(' ')[0]
    const given = read(() => fs.readFileSync(`/proc/${pid}/environ`, 'latin1'))
    if (!file) continue
    const data = /(?:^|\0)ORCA_USER_DATA_PATH=([^\0]*)/.exec(given ?? '')?.[1]
    const whose = Object.keys(places).find((one) => places[one].some((place) => file.startsWith(place))) ?? (given === undefined || /ikarus-desktop/.test(data) ? 'ikarus' : data ? 'orca' : undefined)
    if (whose === app && !file.endsWith('/strace')) found.push({ pid: Number(pid), file, line })
  }
  return found
}
/** The app itself, without its helpers and terminals. */
const main = (who, app) => processes(who, app).filter(({ file, line }) => Object.values(APPS[app]).some((place) => file.startsWith(`${place}/`)) && !/ --type=|daemon|crashpad/.test(line) && (/ serve( |$)|\/orcad\.js /.test(line) || /^\S+\/orca-ide --/.test(line)))

const content = (place) => createHash('sha256').update(fs.readFileSync(place)).digest('hex').slice(0, 16)
/** Files of the agents that both apps share, and the notes. */
function shared(who) {
  const seen = {}
  const walk = (folder) => {
    for (const entry of fs.readdirSync(folder, { withFileTypes: true })) {
      const place = path.join(folder, entry.name)
      if (['own', 'orca'].includes(owner(place, who))) continue
      if (entry.isDirectory()) walk(place)
      else if (owner(place, who) === 'shared') seen[place.replace(who.home, '~')] = entry.isSymbolicLink() ? fs.readlinkSync(place) : content(place)
    }
  }
  walk(who.home)
  return seen
}

const { calls } = JSON.parse(fs.readFileSync(new URL('../calls.json', import.meta.url), 'utf8'))
const OFF = calls.filter((call) => call.word === 'off').flatMap((call) => call.to)
const ON = calls.filter((call) => call.word !== 'off').flatMap((call) => call.to)
/** Whether the list knows this name. Where only a part of a host is off, the recorder looks at the whole address. */
function allowed(name) {
  if (name.includes(':')) return ON.includes(name)
  const address = `https://${name}/`
  return !callIsOff(OFF, address) && (ON.includes(name) || callIsOff(ON.filter((to) => to.includes('.')), address) || OFF.some((to) => to.startsWith(`${name}/`)))
}

/** A computer gets a new boot number with each start, a container keeps that of its host. Both apps ask the number
 *  whether the holder of a lock can still run, so what they wrote before the restart gets the number of an earlier boot. */
function earlierBoot(who) {
  const now = fs.readFileSync('/proc/sys/kernel/random/boot_id', 'utf8').trim()
  const earlier = randomUUID()
  let records = 0
  for (const folder of ['orca', 'ikarus-desktop']) {
    const root = path.join(who.home, '.config', folder)
    for (const place of spawnSync('grep', ['-rlIF', now, root], { encoding: 'utf8' }).stdout.split('\n').filter(Boolean)) {
      const { atime, mtime } = fs.statSync(place)
      fs.writeFileSync(place, fs.readFileSync(place, 'utf8').replaceAll(now, earlier))
      fs.utimesSync(place, atime, mtime)
      records++
    }
    const file = path.join(root, 'orchestration.db')
    if (!fs.existsSync(file)) continue
    const db = new DatabaseSync(file)
    const named = (name) => `"${name.replaceAll('"', '""')}"`
    for (const { name: table } of db.prepare("select name from sqlite_master where type = 'table' and sql not like 'create virtual%' and name not like 'sqlite_%'").all()) {
      for (const { name: column } of db.prepare(`pragma table_info(${named(table)})`).all()) {
        records += Number(db.prepare(`update ${named(table)} set ${named(column)} = replace(${named(column)}, ?, ?) where typeof(${named(column)}) = 'text' and instr(${named(column)}, ?)`).run(now, earlier, now).changes)
      }
    }
    db.close()
    for (const end of ['', '-wal', '-shm']) if (fs.existsSync(file + end)) fs.chownSync(file + end, who.uid, who.uid)
  }
  return records
}

/** How many folders of Ikarus Git holds locked in the project. */
const locked = (who) => as(who, ['git', '-C', 'work/demo', 'worktree', 'list', '--porcelain']).stdout.split('\n\n').filter((one) => one.includes('/ikarus/') && /^locked/m.test(one)).length

const steps = {
  /** A person who has used Orca for a while, with the hooks of the agents in place, a project and notes. */
  async prepare() {
    fs.rmSync(STORE, { recursive: true, force: true })
    fs.mkdirSync(`${STORE}/logs`, { recursive: true })
    const who = account('hour')
    fs.rmSync(who.logs, { recursive: true, force: true })
    who.logs = `${STORE}/logs`
    fs.chmodSync(who.logs, 0o777)
    await orcaWithHooks(who, 6900 + RUN)
    for (const { pid } of main(who, 'orca')) process.kill(pid, 'SIGTERM')
    for (let i = 0; i < 40 && main(who, 'orca').length; i++) await wait(250)
    spawnSync('pkill', ['-KILL', '-u', who.name])
    fs.copyFileSync(new URL('worker.cjs', import.meta.url), `${who.home}/bin/claude`)
    fs.chmodSync(`${who.home}/bin/claude`, 0o755)
    const made = as(who, ['sh', '-c', 'git config --global user.name t && git config --global user.email t@example.invalid && ikarus mainframe init && mkdir -p ~/.slop/cellar/fields/garden && printf "# Blue door\\n\\nThe word is Heron.\\n" > ~/.slop/cellar/fields/garden/door.md && ikarus mainframe commit "Add a door" -- fields/garden/door.md'])
    if (made.status !== 0) throw new Error(`no notes: ${made.stderr}`)
    // Orca also gives its user a command.
    as(who, ['sh', '-c', `mkdir -p ~/.local/bin && ln -sfn ${ORCA.app}/resources/bin/orca-ide ~/.local/bin/orca-ide`])
    fs.writeFileSync(`${STORE}/who.json`, JSON.stringify(who))
    return { shared: shared(who) }
  },

  /** Writes down each name that a program looks up, with the program. Nobody gets an address. */
  async names() {
    if (spawnSync('pgrep', ['-f', 'hour-inside.mjs listen']).status !== 0) {
      spawn(process.execPath, [new URL(import.meta.url).pathname, 'listen'], { detached: true, stdio: 'ignore' }).unref()
    }
    for (let i = 0; i < 40 && !fs.readFileSync('/etc/resolv.conf', 'utf8').includes('127.53.7.1'); i++) await wait(100)
    return { on: fs.readFileSync('/etc/resolv.conf', 'utf8').includes('127.53.7.1') }
  },
  async listen() {
    const service = dgram.createSocket('udp4')
    service.on('message', (question, from) => {
      const parts = []
      let at = 12
      for (; question[at]; at += question[at] + 1) parts.push(question.subarray(at + 1, at + 1 + question[at]).toString())
      const pid = /pid=(\d+)/.exec(spawnSync('ss', ['-Huanp', `sport = :${from.port}`], { encoding: 'utf8' }).stdout)?.[1]
      const row = { at: Date.now(), name: parts.join('.').toLowerCase(), uid: null, file: '', line: '' }
      try {
        row.uid = fs.statSync(`/proc/${pid}`).uid
        row.file = fs.readlinkSync(`/proc/${pid}/exe`)
        row.line = fs.readFileSync(`/proc/${pid}/cmdline`, 'utf8').replaceAll('\0', ' ').slice(0, 200)
      } catch {
        // A program that was gone at once stays without a name. The record of Ikarus says by itself whether it was one of ours.
      }
      fs.appendFileSync(NAMES, `${JSON.stringify(row)}\n`)
      const head = Buffer.from([question[0], question[1], 0x81, 0x83, 0, 1, 0, 0, 0, 0, 0, 0])
      service.send(Buffer.concat([head, question.subarray(12, at + 5)]), from.port, from.address)
    })
    await new Promise((done) => service.bind(53, '127.53.7.1', done))
    fs.writeFileSync('/etc/resolv.conf', 'nameserver 127.53.7.1\noptions ndots:0\n')
    await new Promise(() => {})
  },

  async start({ app, kind, address }) {
    const who = person()
    const begun = Date.now()
    if (kind === 'window' && spawnSync('pgrep', ['-f', `Xvfb ${SCREEN} `]).status !== 0) {
      fs.rmSync(`/tmp/.X${SCREEN.slice(1)}-lock`, { force: true })
      spawn('Xvfb', [SCREEN, '-screen', '0', '1280x800x24', '-nolisten', 'tcp'], { detached: true, stdio: 'ignore' }).unref()
      await wait(700)
    }
    const line = kind === 'window'
      ? [path.join(APPS[app].app, 'orca-ide'), '--no-sandbox', '--disable-gpu', ...(app === 'ikarus' ? [`--remote-debugging-port=${DOOR}`] : [])]
      : [program(app, kind), 'serve', '--bind', address, '--json', ...(app === 'orca' ? ['--port', '6768'] : [])]
    const out = fs.openSync(`${STORE}/logs/${app}.log`, 'a')
    const more = { DISPLAY: SCREEN, ...(app === 'ikarus' ? { IKARUS_BIND_ADDRESS: address } : {}) }
    spawn((app === 'ikarus' ? [...watched(), ...line] : line)[0], (app === 'ikarus' ? [...watched(), ...line] : line).slice(1), { uid: who.uid, gid: who.uid, cwd: who.home, env: environment(who, more), stdio: ['ignore', out, out], detached: true }).unref()
    for (let i = 0; i < 180; i++) {
      const said = await steps.ask({ app, kind, args: ['status'], quiet: true })
      // A window answers before its page can take work.
      if (said.result?.runtime?.reachable && (kind === 'server' || said.result.graph?.state === 'ready')) return { ok: true, ms: Date.now() - begun }
      await wait(400)
    }
    return { ok: false, ms: Date.now() - begun, log: fs.readFileSync(`${STORE}/logs/${app}.log`, 'utf8').slice(-600) }
  },

  /** As a user ends it. Its terminals go on, as on a real computer. */
  async stop({ app }) {
    const who = person()
    const before = main(who, app)
    for (const { pid } of before) process.kill(pid, 'SIGTERM')
    const begin = Date.now()
    while (Date.now() - begin < 60000 && main(who, app).length) await wait(250)
    return { ended: before.length, ms: Date.now() - begin, still: main(who, app).map(({ line }) => line.slice(0, 120)) }
  },

  async ask({ app, kind, args, quiet }) {
    const who = person()
    const line = [program(app, kind), ...args, '--json']
    const answer = spawnSync(...(([first, ...rest]) => [first, rest])(app === 'ikarus' && !quiet ? [...watched(), ...line] : line), { uid: who.uid, gid: who.uid, cwd: `${who.home}/work/demo`, env: environment(who), encoding: 'utf8', timeout: 90000, maxBuffer: 1 << 26 })
    try {
      return JSON.parse(answer.stdout)
    } catch {
      return { ok: false, error: answer.stderr || answer.stdout || String(answer.error ?? `ended with ${answer.status}`) }
    }
  },

  async worker() {
    const file = `${person().home}/seen/worker.jsonl`
    return fs.existsSync(file) ? fs.readFileSync(file, 'utf8').trim().split('\n').map((line) => JSON.parse(line)) : []
  },

  async listening() {
    return sockets(person())
  },

  async page({ text }) {
    return { shows: await inWindow(DOOR, `(async () => { for (let i = 0; i < 40; i++) { if (document.body.innerText.includes(${JSON.stringify(text)})) return true; await new Promise((done) => setTimeout(done, 250)) } return document.body.innerText.slice(0, 300) })()`) }
  },

  async notes() {
    const who = person()
    const log = as(who, ['ikarus', 'mainframe', 'log']).stdout
    return { log: log.slice(0, 1500), open: as(who, ['ikarus', 'mainframe', 'status', '--porcelain']).stdout, text: fs.readFileSync(`${who.home}/.slop/cellar/fields/garden/door.md`, 'utf8') }
  },

  async state() {
    const who = person()
    const log = fs.readFileSync(`${STORE}/logs/ikarus.log`, 'utf8')
    const scripts = path.join(who.home, '.orca/agent-hooks')
    const ofOrca = Object.fromEntries(fs.readdirSync(scripts, { withFileTypes: true }).filter((entry) => entry.isFile()).map(({ name }) => [`~/.orca/agent-hooks/${name}`, content(path.join(scripts, name))]))
    return { shared: shared(who), theirs: { ...shared(who), ...ofOrca }, held: [...new Set([...log.matchAll(/^Ikarus leaves (\S+) as it is/gm)].map((match) => path.basename(match[1])))] }
  },

  /** After the computer itself started again. The folder for short-lived files is empty then, as on a Linux that is in use. */
  async woke() {
    const who = person()
    for (const name of fs.readdirSync('/tmp')) {
      const place = `/tmp/${name}`
      if (fs.lstatSync(place).uid === who.uid) fs.rmSync(place, { recursive: true, force: true })
    }
    const running = processes(who, 'ikarus').length + processes(who, 'orca').length
    return { running, records: running ? 0 : earlierBoot(who) }
  },

  /** An open "New workspace" readies a folder before anybody asks for it, and locks it. Git then keeps it in its list after the folder is gone. */
  async ready() {
    const who = person()
    const projects = JSON.parse(await inWindow(DOOR, 'window.api.repos.list().then(JSON.stringify)'))
    const mine = projects.find((project) => project.path === `${who.home}/work/demo`)
    await inWindow(DOOR, `window.api.worktrees.prefetchCreateBase({ repoId: ${JSON.stringify(mine?.id)} }).then(() => 'asked')`)
    for (let i = 0; i < 120 && !locked(who); i++) await wait(250)
    return { locked: locked(who) }
  },

  /** The button of the app that removes what the app added. It may not take the command, the hooks or the scripts of Orca, and name no command that removes Orca. */
  async removal() {
    const who = person()
    const plan = JSON.parse(await inWindow(DOOR, 'window.api.orcaUninstall.getPlan().then(JSON.stringify)'))
    const before = shared(who)
    const done = JSON.parse(await inWindow(DOOR, `window.api.orcaUninstall.commitPlan(${JSON.stringify(plan.planId)}, () => {}).then(JSON.stringify)`))
    await wait(1000)
    const after = shared(who)
    return { command: plan.cliCommand, advice: plan.removeAppCommand, ended: done.status, changed: Object.keys({ ...before, ...after }).filter((place) => before[place] !== after[place]), scripts: fs.readdirSync(path.join(who.home, '.orca/agent-hooks')).length }
  },

  /** The way back, as the page says it. Each folder has its full name, because the command ikarus also keeps files below /tmp/ikarus-. */
  async leave({ kind, unlock }) {
    const who = person()
    const before = processes(who, 'ikarus').length
    await steps.stop({ app: 'ikarus' })
    as(who, ['pkill', '-u', who.name, '-f', `${IKARUS.app}/|${IKARUS.server}/`])
    for (let i = 0; i < 40 && processes(who, 'ikarus').length; i++) await wait(250)
    for (const folder of ['.config/ikarus-desktop', '.local/share/ikarus-desktop', '.cache/ikarus-desktop', '.ikarus', 'ikarus'].map((one) => path.join(who.home, one))) fs.rmSync(folder, { recursive: true, force: true })
    for (const folder of [`.ikarus-daemon-${who.uid}`, `ikarus-clipboard-files-${who.uid}`, 'ikarus-jcode'].map((one) => path.join('/tmp', one))) if (fs.existsSync(folder) && fs.lstatSync(folder).uid === who.uid) fs.rmSync(folder, { recursive: true })
    const held = locked(who)
    // The lines of the page, in the folder of the project.
    if (unlock) as(who, ['sh', '-c', `cd work/demo && git worktree list --porcelain | sed -n "s|^worktree \\(.*/ikarus/workspaces/.*\\)|\\1|p" | while read -r folder; do git worktree unlock "$folder"; done`])
    as(who, ['git', '-C', 'work/demo', 'worktree', 'prune'])
    return { kind, before, held }
  },
  async left() {
    const who = person()
    const files = spawnSync('find', [who.home, '/tmp', '-user', who.name, '-iname', '*ikarus*', '-not', '-path', `${who.home}/work/demo/.git/*`], { encoding: 'utf8' }).stdout.split('\n').filter(Boolean)
    const trees = as(who, ['git', '-C', 'work/demo', 'worktree', 'list']).stdout.split('\n').filter((line) => line.includes('/ikarus/'))
    return { programs: processes(who, 'ikarus').map(({ line }) => line.slice(0, 160)), files, trees, ports: sockets(who).filter((place) => place.endsWith(':6868')) }
  },

  /** What a broken Ikarus, a broken way back or a broken computer would leave behind. */
  async plant({ name }) {
    const who = person()
    const ours = (...line) => spawnSync(watched()[0], [...watched().slice(1), path.join(IKARUS.app, 'orca-ide'), '-e', ...line], { uid: who.uid, gid: who.uid, cwd: who.home, env: environment(who, { ELECTRON_RUN_AS_NODE: '1' }), encoding: 'utf8' })
    const live = (line) => spawn('sh', ['-c', line], { uid: who.uid, gid: who.uid, cwd: who.home, env: environment(who, { ORCA_USER_DATA_PATH: `${who.home}/.config/ikarus-desktop` }), stdio: 'ignore', detached: true }).unref()
    const plants = {
      'one-key': () => as(who, ['sh', '-c', 'mkdir -p ~/.config/ikarus-desktop && cp ~/.config/orca/orca-e2ee-keypair.json ~/.config/ikarus-desktop/']),
      'wide-address': () => live(`exec ${process.execPath} -e "require('node:net').createServer().listen(6868, '127.0.0.1')"`),
      'app-writes-note': () => ours(`require('node:fs').writeFileSync(process.env.HOME + '/.slop/cellar/planted.md', '')`),
      'a-call': () => ours(`require('node:dns').lookup('planted.example', () => {})`),
      'own-command': () => as(who, ['ln', '-sfn', `${IKARUS.app}/resources/bin/orca-ide`, '.local/bin/orca-ide']),
      'switch-writes': () => as(who, ['sh', '-c', 'echo >> ~/.claude/settings.json']),
      'a-rest': () => live('exec sleep 900'),
      'a-file': () => fs.writeFileSync(`${who.home}/.config/ikarus-left`, '')
    }
    const done = await plants[name]()
    if (name === 'a-file') fs.chownSync(`${who.home}/.config/ikarus-left`, who.uid, who.uid)
    await wait(1500)
    return { status: done?.status ?? 0, said: done?.stderr }
  },

  async judge({ kind, near }) {
    const who = person()
    const logs = fs.readdirSync(who.logs)
    who.traces = [...new Set(logs.filter((name) => name.startsWith('trace-')).map((name) => path.join(who.logs, name.slice(0, name.lastIndexOf('.')))))]
    judge(who, kind, { programs: NOTES, folders: ['.slop', '.local/share/slop'].map((one) => path.join(who.home, one)) })
    // The record of the system follows each program of Ikarus, so it holds every name they asked for. A number in place of a name needs no question.
    const asked = new Map()
    for (const name of logs.filter((one) => one.startsWith('trace-'))) {
      const record = fs.readFileSync(path.join(who.logs, name), 'utf8')
      const program = /^execve\("([^"]*)"/m.exec(record)?.[1] ?? 'a program of Ikarus'
      for (const one of askedIn(record)) asked.set(one, program)
      for (const [, v4, v6] of record.matchAll(/^connect\(.*?(?:inet_addr\("([^"]*)"\)|inet_pton\(AF_INET6, "([^"]*)")/gm)) {
        const number = v4 ?? v6
        if (!/^(127\.|0\.0\.0\.0$|::1?$|::ffff:127\.)/.test(number) && !near.some((address) => number.endsWith(address))) asked.set(number, 'its number')
      }
    }
    // The command that only asks for the state is not recorded. The list of names knows it by its program.
    const names = fs.existsSync(NAMES) ? fs.readFileSync(NAMES, 'utf8').trim().split('\n').filter(Boolean).map((line) => JSON.parse(line)) : []
    for (const row of names) if (row.uid === who.uid && Object.values(IKARUS).some((place) => row.file.startsWith(`${place}/`))) asked.set(row.name, row.line)
    return { lines, asked: [...asked.keys()], wrong: [...asked].filter(([name]) => !allowed(name)).map(([name, line]) => `${name} by ${line}`) }
  }
}

const [step, more] = process.argv.slice(2)
if (!steps[step]) throw new Error(`no step has the name ${step}`)
if (!HERE || process.getuid() !== 0) throw new Error('runs as root in a container')
// A long answer is written in parts, so the program waits for the last one.
process.stdout.write(`${JSON.stringify(await steps[step](more ? JSON.parse(more) : {}))}\n`, () => process.exit(0))
