// Starts the built programs in a closed container, as root: node fork/test/rehearsal.mjs link|watch|port|words [the one case]
// Expects Orca in /opt/Orca and /srv/orca, Ikarus in /opt/Ikarus and /srv/ikarus. Needs strace, Xvfb and no way out,
// and for port also the right to add a network adapter (docker exec --privileged).
// For words also our own program in IKARUS_COMMAND and Orca's command in /usr/bin/orca-ide, as its package puts it there.
import { execFileSync, spawn, spawnSync } from 'node:child_process'
import { createHash, randomUUID } from 'node:crypto'
import fs from 'node:fs'
import { createServer } from 'node:net'
import { networkInterfaces } from 'node:os'
import path from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { names, owner, readWatch, traced } from './watch.mjs'

const brand = JSON.parse(fs.readFileSync(new URL('../brand.json', import.meta.url), 'utf8'))
const serverIn = (folder) => path.join(folder, fs.readdirSync(folder).find((name) => name.startsWith('orca-server-')))
export const ORCA = { server: serverIn('/srv/orca'), app: '/opt/Orca' }
export const IKARUS = { server: process.env.IKARUS_SERVER ?? serverIn('/srv/ikarus'), app: process.env.IKARUS_APP ?? '/opt/Ikarus' }
const AGENTS = { claude: 'claude', codex: 'codex', opencode: 'opencode', antigravity: 'agy' }
// Several runs at once need accounts and addresses of their own. A window without one would take that of a port run.
export const RUN = Number(process.env.REHEARSAL_RUN ?? 0)
export const HERE = `127.77.${RUN}.10`
const ONE = process.argv[3]
const SENTENCE = /^Ikarus did not start, because \S.* leads into \S.*, a folder of Orca\. Remove that link and start Ikarus again\.$/
export const wait = (ms) => new Promise((done) => setTimeout(done, ms))
export const lines = []
let red = 0
function check(name, ok, detail = '') {
  if (!ok) red++
  const line = `${ok ? 'ok ' : 'RED'} ${name}${ok || !detail ? '' : `: ${detail}`}`
  lines.push(line)
  console.log(line)
}
/** A word that names no case would run nothing and look green. */
function chosen(cases) {
  if (ONE && !cases.includes(ONE)) broken(`no case has the name ${ONE}`)
  return cases.filter((name) => !ONE || name === ONE)
}
const broken = (why) => {
  console.log(`BROKEN ${why}`)
  process.exit(3)
}

export function account(kind) {
  const name = `${kind}r${RUN}`
  spawnSync('pkill', ['-KILL', '-u', name])
  // On a busy computer useradd gives up after 15 s behind the accounts of the other runs, so they queue up here.
  if (spawnSync('id', [name]).status !== 0) execFileSync('flock', ['-w', '120', '/run/accounts', 'useradd', '-M', '-s', '/bin/bash', name])
  const home = `/home/${name}`
  const uid = Number(execFileSync('id', ['-u', name], { encoding: 'utf8' }))
  for (const folder of [home, `/tmp/.ikarus-daemon-${uid}`, `/tmp/.orca-daemon-${uid}`, `/tmp/ikarus-clipboard-files-${uid}`]) fs.rmSync(folder, { recursive: true, force: true })
  for (const folder of ['bin', 'seen', 'work/demo', '.claude', '.codex', '.config/opencode', '.gemini']) fs.mkdirSync(path.join(home, folder), { recursive: true })
  fs.writeFileSync(`${home}/.claude/settings.json`, '{}\n')
  for (const file of ['.bashrc', '.profile']) fs.writeFileSync(path.join(home, file), 'PATH=$HOME/bin:$PATH\n')
  for (const program of Object.values(AGENTS)) {
    fs.copyFileSync(new URL('agent.cjs', import.meta.url), `${home}/bin/${program}`)
    fs.chmodSync(`${home}/bin/${program}`, 0o755)
  }
  execFileSync('chown', ['-R', `${name}:`, home])
  const who = { name, home, uid, logs: fs.mkdtempSync('/tmp/rehearsal-') }
  fs.chmodSync(who.logs, 0o777)
  as(who, ['sh', '-c', 'cd work/demo && git init -q -b main && git -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m a'])
  return who
}

export const environment = (who, more = {}) => ({
  HOME: who.home, USER: who.name, LOGNAME: who.name, SHELL: '/bin/bash', LANG: 'C.UTF-8',
  PATH: `${who.home}/bin:/usr/local/bin:/usr/bin:/bin`, ...more
})
const identity = (who) => ({ uid: who.uid, gid: who.uid, cwd: who.home })
export function as(who, command, more = {}, timeout = 30000) {
  return spawnSync(command[0], command.slice(1), { ...identity(who), env: environment(who, more), encoding: 'utf8', timeout })
}
export function start(who, log, command, more = {}) {
  const out = fs.openSync(path.join(who.logs, log), 'a')
  return spawn(command[0], command.slice(1), { ...identity(who), env: environment(who, more), stdio: ['ignore', out, out], detached: true })
}
export const command = (programs) => path.join(programs.server, 'bin/orca-ide')
async function cli(who, programs, ...args) {
  const line = [command(programs), ...args, '--json']
  // The command writes by itself too. Only the calls that wait for a start are not watched.
  const watched = programs === IKARUS && who.traces && args[0] !== 'status'
  if (watched) who.traces.push(path.join(who.logs, `command${who.traces.length}`))
  const answer = as(who, watched ? [...traced(who.traces.at(-1)), ...line] : line, programs === IKARUS ? who.handed : {})
  try {
    return JSON.parse(answer.stdout)
  } catch {
    return { ok: false, error: answer.stderr || answer.stdout }
  }
}
async function ready(who, programs, seconds = 30) {
  for (let i = 0; i < seconds * 2; i++) {
    if ((await cli(who, programs, 'status')).result?.runtime?.reachable) return true
    await wait(500)
  }
  return false
}
async function stop(who) {
  // The helpers of a window end with it. Without its helper for graphics it would crash and leave a file in the home.
  const running = spawnSync('pgrep', ['-u', who.name, '-a'], { encoding: 'utf8' }).stdout.split('\n').filter((line) => line && !line.includes(' --type='))
  for (const line of running) spawnSync('kill', ['-TERM', line.split(' ')[0]])
  for (let i = 0; i < 20; i++) {
    if (spawnSync('pgrep', ['-u', who.name]).status !== 0) return
    await wait(250)
  }
  spawnSync('pkill', ['-KILL', '-u', who.name])
}

/** Content, rights and time of every file outside the folders of Ikarus. */
function snapshot(who) {
  const seen = new Map()
  const walk = (folder) => {
    for (const entry of fs.readdirSync(folder, { withFileTypes: true })) {
      const place = path.join(folder, entry.name)
      if (owner(place, who) === 'own') continue
      const stat = fs.lstatSync(place)
      const content = entry.isFile() ? createHash('sha256').update(fs.readFileSync(place)).digest('hex') : entry.isSymbolicLink() ? fs.readlinkSync(place) : ''
      seen.set(place, [stat.mode, stat.uid, entry.isDirectory() ? '' : stat.mtimeMs, content].join(' '))
      if (entry.isDirectory()) walk(place)
    }
  }
  walk(who.home)
  return seen
}
const differences = (before, after) => [...new Set([...before.keys(), ...after.keys()])].filter((place) => before.get(place) !== after.get(place))

function screen() {
  const display = `:${100 + (process.pid % 20000)}`
  const x = spawn('Xvfb', [display, '-screen', '0', '1280x800x24', '-nolisten', 'tcp'], { stdio: 'ignore' })
  return { display, close: () => x.kill() }
}
const window = (programs) => [path.join(programs.app, 'orca-ide'), '--no-sandbox', '--disable-gpu']
const helper = (name) => [path.join(IKARUS.app, 'orca-ide'), path.join(IKARUS.app, 'resources/app.asar.unpacked/out/main', name)]

async function link() {
  const programs = {
    server: () => [[command(IKARUS), 'serve', '--port', '0', '--bind', HERE, '--json']],
    'command of the server': () => [[command(IKARUS), 'status', '--json']],
    'command of the app': () => [[path.join(IKARUS.app, 'resources/bin/orca-ide'), 'status', '--json']],
    'writing command': () => [[command(IKARUS), 'agent', 'hooks', 'off', '--json']],
    window: (shown) => [window(IKARUS), { DISPLAY: shown, IKARUS_BIND_ADDRESS: HERE }],
    'terminal helper': () => [helper('daemon-entry.js'), { ELECTRON_RUN_AS_NODE: '1' }],
    'second terminal helper': () => [helper('daemon-relay-entry.js'), { ELECTRON_RUN_AS_NODE: '1' }]
  }
  const links = {
    'the data folder': ['.config/orca', '.config/ikarus-desktop'],
    'the user folder': ['.orca', '.ikarus'],
    'an entry of the data folder': ['.config/orca/logs', '.config/ikarus-desktop/logs'],
    'a folder far below': ['.config/orca/logs', '.config/ikarus-desktop/profiles/one/logs']
  }
  const release = JSON.parse(fs.readFileSync(path.join(IKARUS.app, 'resources/app.asar.unpacked/out/package.json'), 'utf8')).version
  const shown = screen()
  await wait(700)
  await Promise.all(chosen([...Object.keys(links), 'control']).filter((what) => links[what]).map(async (what, n) => {
    const [target, place] = links[what]
    const who = account(`link${n}`)
    as(who, ['sh', '-c', `mkdir -p .config/orca/logs .orca "$(dirname ${place})" && echo keep > .config/orca/logs/a && echo keep > .orca/a && ln -s "$HOME/${target}" "${place}"`])
    // Orca keeps a downloaded program in its folder, and the command would start it before any code of ours.
    const cached = `.config/orca/runtime/bun-aot/${release}`
    as(who, ['sh', '-c', `mkdir -p ${cached} && touch ${cached}/.cli-enabled && printf '#!/bin/sh\\necho ran > "$HOME/early"\\n' > ${cached}/orca-runtime && chmod 755 ${cached}/orca-runtime`])
    const before = snapshot(who)
    await Promise.all(Object.entries(programs).map(async ([name, make], i) => {
      const [line, more] = make(shown.display)
      const trace = path.join(who.logs, `trace${i}`)
      const log = `link${i}`
      const child = start(who, log, [...traced(trace), ...line], more)
      const code = await Promise.race([new Promise((done) => child.on('exit', done)), wait(25000).then(() => 'still running')])
      const said = fs.readFileSync(path.join(who.logs, log), 'utf8').split('\n').filter((l) => SENTENCE.test(l))
      const { programs: ran, changed } = readWatch(trace, who.home)
      if (ran.size === 0) broken(`${name} was not watched`)
      const wrote = [...changed.keys()].filter((p) => !/^\/(dev\/|proc\/|memfd:)/.test(p))
      if (what === 'a folder far below' && name.startsWith('command of')) {
        // These two only ask the app, and they do not walk the folders each time.
        const theirs = wrote.filter((p) => owner(p, who) !== 'own' && owner(p, who) !== 'throwaway')
        check(`link, ${what}, ${name}: answers without a walk`, code !== 78 && code !== 'still running' && !said.length, `ended with ${code}`)
        check(`link, ${what}, ${name}: nothing written outside our folders`, theirs.length === 0, theirs.slice(0, 3).join(', '))
        return
      }
      check(`link, ${what}, ${name}: refused`, code === 78, `ended with ${code}`)
      check(`link, ${what}, ${name}: one sentence`, said.length === 1, `${said.length} sentences`)
      check(`link, ${what}, ${name}: nothing written before`, wrote.length === 0, wrote.slice(0, 3).join(', '))
    }))
    await stop(who)
    check(`link, ${what}: the files of Orca are unchanged`, differences(before, snapshot(who)).length === 0, differences(before, snapshot(who)).join(', '))
  }))
  shown.close()
  if (ONE && ONE !== 'control') return
  // The control: the same start without such a link works, also a second time with the links that Ikarus made itself.
  // Here the agents of the user hold links into Orca, and ours lead to those.
  const who = account('link9')
  as(who, ['sh', '-c', `mkdir -p .config/orca/skill .config/orca/plugins .orca .claude/skills .codex/skills settings
    echo keep > .config/orca/plugins/one.js && echo keep > .config/orca/skill/SKILL.md
    for place in .claude/skills/one .codex/skills/one; do ln -s "$HOME/.config/orca/skill" $place; done
    ln -s "$HOME/.config/orca/plugins" settings/plugins`])
  who.handed = { OPENCODE_CONFIG_DIR: `${who.home}/settings` }
  const serve = () => start(who, 'server', [command(IKARUS), 'serve', '--port', '6899', '--bind', HERE, '--json'], who.handed)
  serve()
  check('link, control: the server starts', await ready(who, IKARUS))
  await cli(who, IKARUS, 'repo', 'add', '--path', `${who.home}/work/demo`)
  for (const agent of ['opencode', 'codex']) await cli(who, IKARUS, 'worktree', 'create', '--repo', `path:${who.home}/work/demo`, '--name', agent, '--agent', agent)
  for (let i = 0; i < 30 && !['opencode', 'codex'].every((name) => fs.existsSync(`${who.home}/seen/${name}`)); i++) await wait(500)
  await stop(who)
  const made = spawnSync('find', [`${who.home}/.config/ikarus-desktop`, '-type', 'l', '-printf', '%P to %l\n'], { encoding: 'utf8' }).stdout.split('\n')
  check('link, control: Ikarus made links to what the agents read', made.some((l) => l.includes('plugins/one.js to ')), made.join(', '))
  serve()
  check('link, control: the server starts again with its own links', await ready(who, IKARUS), fs.readFileSync(path.join(who.logs, 'server'), 'utf8').split('\n').find((l) => SENTENCE.test(l)))
  await stop(who)
}

/** Starts a program of Ikarus under watch. All traces of an account are judged together. */
function startWatched(who, kind, [line, more]) {
  who.traces ??= []
  who.traces.push(path.join(who.logs, `trace-${kind}-${who.traces.length}`))
  return start(who, kind, [...traced(who.traces.at(-1)), ...line], { ...who.handed, ...more })
}

async function work(who, kind, launch) {
  startWatched(who, kind, launch)
  check(`watch, ${kind}: answers`, await ready(who, IKARUS, 45), 'no answer')
  check(`watch, ${kind}: takes a project`, (await cli(who, IKARUS, 'repo', 'add', '--path', `${who.home}/work/demo`)).ok)
  const places = []
  for (const agent of Object.keys(AGENTS)) {
    const made = await cli(who, IKARUS, 'worktree', 'create', '--repo', `path:${who.home}/work/demo`, '--name', `${kind}-${agent}`, '--agent', agent)
    if (!made.ok) check(`watch, ${kind}: a workspace with ${agent}`, false, JSON.stringify(made.error).slice(0, 200))
    places.push(made.result?.worktree?.path ?? '')
  }
  check(`watch, ${kind}: workspaces in our own folder`, places.every((p) => p.startsWith(`${who.home}/ikarus/workspaces/`)), places.join(', '))
  for (let i = 0; i < 30 && Object.values(AGENTS).some((a) => !fs.existsSync(`${who.home}/seen/${a}`)); i++) await wait(500)
  for (const program of Object.values(AGENTS)) check(`watch, ${kind}: ${program} ran`, fs.existsSync(`${who.home}/seen/${program}`))
  const term = await cli(who, IKARUS, 'terminal', 'create', '--worktree', `path:${places[0]}`)
  const handle = term.result?.terminal?.handle ?? term.result?.handle
  await wait(1500)
  await cli(who, IKARUS, 'terminal', 'send', '--terminal', String(handle), '--text', 'echo typed > "$HOME/seen/typed"', '--enter')
  for (let i = 0; i < 20 && !fs.existsSync(`${who.home}/seen/typed`); i++) await wait(250)
  check(`watch, ${kind}: a terminal takes text`, fs.existsSync(`${who.home}/seen/typed`), JSON.stringify(term.error ?? handle))
}

export function judge(who, kind, byRight) {
  const by = { orca: [], other: [], shared: [], throwaway: [], desktop: [], own: [] }
  const leading = []
  let programs = 0
  const watches = who.traces.map((trace) => [trace, readWatch(trace, who.home, byRight)])
  // A throwaway name is ours only when one of our programs made it. Otherwise it may be one of Orca's.
  const top = (place) => place.split('/').slice(0, 3).join('/')
  const made = new Set(watches.flatMap(([, watch]) => [...watch.made]))
  for (const [trace, seen] of watches) {
    if (!seen.programs.size || seen.lost) broken(`${kind}: ${seen.programs.size} programs were watched and ${seen.lost} processes lost in ${path.basename(trace)}`)
    programs += seen.programs.size
    for (const [link, target] of seen.links) if (names(target, seen.links).some((one) => owner(one, who) === 'orca')) leading.push(`${link} to ${target}`)
    for (const [place, line] of seen.changed) {
      // A call that works on a link itself changes nothing behind it.
      const all = /^(unlink|rename|symlink|link|lchown|lsetxattr|rmdir)|AT_SYMLINK_NOFOLLOW/.test(line) ? [...new Set([place, ...names(path.dirname(place), seen.links).map((folder) => path.join(folder, path.basename(place)))])] : names(place, seen.links)
      const owners = all.map((one) => [owner(one, who), one])
      const [whose, one] = ['orca', 'shared', 'other'].map((word) => owners.find(([found]) => found === word)).find(Boolean) ?? owners[0]
      by[whose === 'throwaway' && !made.has(top(one)) ? 'other' : whose].push(one === place ? place : `${place} (${one})`)
    }
  }
  if (programs < 5) broken(`${kind}: only ${programs} programs were watched`)
  // The order follows the processes and changes on a busy computer, so a short list would leave out another place each time.
  const some = (places) => [...new Set(places)].slice(0, 200).join(', ')
  check(`watch, ${kind}: no link into a folder of Orca`, leading.length === 0, some(leading))
  check(`watch, ${kind}: no folder of Orca touched`, by.orca.length === 0, some(by.orca))
  check(`watch, ${kind}: no file touched that Orca and the agents share`, by.shared.length === 0, some(by.shared))
  check(`watch, ${kind}: no unknown place touched`, by.other.length === 0, some(by.other))
  console.log(`    ${kind}: ${programs} programs in ${who.traces.length} watches, ${by.own.length} own places, ${by.throwaway.length} throwaway`)
}

/** What changed outside our own folders, without the two bytes of the desktop library. */
const ofOthers = (who, first) => differences(first, snapshot(who)).filter((place) => owner(place, who) !== 'desktop')

/** The agents whose status an app has heard and saved. */
function savedStatus(file) {
  const db = new DatabaseSync(file, { readOnly: true })
  const rows = db.prepare('select value from rows').all()
  db.close()
  return new Set(rows.map((row) => /"source":"(\w+)"/.exec(row.value)?.[1]).filter(Boolean))
}

/** What the page in the window of the app answers. */
export async function inWindow(port, question) {
  let page
  for (let i = 0; i < 80 && !page; i++) {
    page = await fetch(`http://127.0.0.1:${port}/json`).then((reply) => reply.json()).then((all) => all.find((one) => one.type === 'page'), () => undefined)
    if (!page) await wait(250)
  }
  if (!page) return 'no window'
  const line = new WebSocket(page.webSocketDebuggerUrl)
  await new Promise((open) => line.addEventListener('open', open))
  let id = 0
  const ask = async (expression) => {
    const mine = (id += 1)
    const answer = new Promise((done) => line.addEventListener('message', (message) => {
      const said = JSON.parse(message.data)
      if (said.id === mine) done(said)
    }))
    line.send(JSON.stringify({ id: mine, method: 'Runtime.evaluate', params: { expression, awaitPromise: true, returnByValue: true } }))
    return Promise.race([answer, wait(60000).then(() => ({}))])
  }
  // The page is there before its own functions are.
  for (let i = 0; i < 160 && (await ask('typeof window.api')).result?.result?.value !== 'object'; i++) await wait(250)
  const { result } = await ask(question)
  line.close()
  return result?.exceptionDetails?.exception?.description ?? result?.result?.value ?? 'no answer'
}

/** Orca puts the hooks for all four agents into their files, as on a computer where it is in use. */
export async function orcaWithHooks(who, port) {
  start(who, 'orca', [command(ORCA), 'serve', '--port', String(port), '--bind', HERE, '--json'])
  if (!(await ready(who, ORCA, 120))) broken('Orca did not start')
  await cli(who, ORCA, 'repo', 'add', '--path', `${who.home}/work/demo`)
  const on = await cli(who, ORCA, 'agent', 'hooks', 'on')
  if (!on.ok) broken(`Orca did not switch the hooks on: ${JSON.stringify(on.error).slice(0, 200)}`)
  const files = ['.claude/settings.json', '.codex/hooks.json', '.gemini/config/hooks.json', '.config/opencode/plugins/orca-opencode-status.js']
  const missing = () => files.filter((file) => !(fs.existsSync(path.join(who.home, file)) && /agent.hook/i.test(fs.readFileSync(path.join(who.home, file), 'utf8'))))
  for (let i = 0; i < 40 && missing().length; i++) await wait(250)
  if (missing().length) broken(`Orca did not write ${missing().join(', ')}`)
  // It goes on with its own work on these files for a moment.
  for (let i = 0, last; i < 20; i++) {
    let now
    try {
      now = [...snapshot(who)].join()
    } catch (error) {
      // A file that Orca takes away during the look shows that it still works.
      if (error.code !== 'ENOENT') throw error
    }
    if (now && now === last) break
    last = now
    await wait(1000)
  }
}

/** The key of a server opens it for its paired phones, so the two apps must never have the same one. */
export function keys(who, kind) {
  const [theirs, ours] = ['orca', 'ikarus-desktop'].map((folder) => {
    try {
      return fs.readFileSync(path.join(who.home, '.config', folder, 'orca-e2ee-keypair.json'), 'utf8')
    } catch {
      return ''
    }
  })
  check(`watch, ${kind}: a pairing key of our own`, theirs !== '' && ours !== '' && theirs !== ours, ours ? 'it is the one of Orca' : 'no key')
}

async function watch() {
  const shown = screen()
  const cases = {
    server: async () => {
      // Orca worked here before and is closed, so any changed file is the work of Ikarus.
      const who = account('watch1')
      start(who, 'orca', [command(ORCA), 'serve', '--port', '6771', '--bind', HERE, '--json'])
      if (!(await ready(who, ORCA, 120))) broken('Orca did not start')
      await cli(who, ORCA, 'repo', 'add', '--path', `${who.home}/work/demo`)
      await stop(who)
      // Its user also keeps a second Orca in a folder of his own, and Ikarus is started from a terminal of that one.
      if (as(who, ['cp', '-a', '.config/orca', 'theirs']).status !== 0 || !fs.existsSync(`${who.home}/theirs/orca-e2ee-keypair.json`)) broken('no second folder of Orca')
      who.handed = { ORCA_USER_DATA_PATH: `${who.home}/theirs`, ORCA_USER_DATA: `${who.home}/theirs`, ORCA_TERMINAL_HANDLE: 'term_x', ORCA_PANE_KEY: 'x' }
      const before = snapshot(who)
      await work(who, 'server', [[command(IKARUS), 'serve', '--port', '6871', '--bind', HERE, '--json']])
      await stop(who)
      judge(who, 'server')
      keys(who, 'server')
      const changed = differences(before, snapshot(who))
      check('watch, server: all files of others have the same checksum', changed.length === 0, changed.join(', '))
    },
    window: async () => {
      // Here Orca runs the whole time beside the window of Ikarus.
      const who = account('watch2')
      start(who, 'orca', [command(ORCA), 'serve', '--port', '6768', '--bind', HERE, '--json'])
      if (!(await ready(who, ORCA, 120))) broken('Orca did not start')
      // Both apps clean up by name in the folder for all programs. What Orca left there a month ago is not ours to delete.
      const left = [`/tmp/orca-clipboard-file-1700000000000-${randomUUID()}`, `/tmp/orca-launch-${randomUUID().slice(0, 8)}.sh`]
      as(who, ['sh', '-c', 'mkdir -m 700 "$0" && echo keep > "$0/a" && echo keep > "$1" && touch -d "30 days ago" "$0/a" "$0" "$1"', ...left])
      await work(who, 'window', [window(IKARUS), { DISPLAY: shown.display, IKARUS_BIND_ADDRESS: HERE }])
      const titles = execFileSync('xwininfo', ['-root', '-tree', '-display', shown.display], { encoding: 'utf8' })
      const ours = [...titles.matchAll(/"([^"]*)": \("ikarus-desktop"/g)].map((match) => match[1])
      check('watch, window: has our name', ours.includes('Ikarus') && !ours.includes('Orca'), ours.join(', '))
      // The app cleans up about 60 s after its start and writes this file when it is done.
      const done = `/tmp/ikarus-clipboard-files-${who.uid}/.legacy-cleanup-complete`
      for (let i = 0; i < 160 && !fs.existsSync(done); i++) await wait(500)
      check('watch, window: cleaned up in our own folder', fs.existsSync(done))
      check('watch, window: old files of Orca are still there', left.every((place) => fs.existsSync(place)), left.filter((place) => !fs.existsSync(place)).join(', '))
      for (const place of left) fs.rmSync(place, { recursive: true, force: true })
      check('watch, window: Orca still answers beside it', (await cli(who, ORCA, 'status')).result?.runtime?.reachable === true)
      await stop(who)
      judge(who, 'window')
      keys(who, 'window')
    },
    shared: async () => {
      // Orca has its hooks in the files of the agents and is closed, so any changed file is the work of Ikarus.
      const who = account('watch4')
      await orcaWithHooks(who, 6772)
      await stop(who)
      // SQLite writes files beside a database that it only reads.
      const database = '.local/share/opencode/opencode.db'
      const make = `const { DatabaseSync } = require('node:sqlite'); const db = new DatabaseSync('${database}'); db.exec("pragma journal_mode=wal; create table session(id text primary key, project_id text, parent_id text, slug text, directory text, title text, version text, time_created integer, time_updated integer); create table message(id text primary key, session_id text, time_created integer, time_updated integer, data text); create table part(id text primary key, message_id text, session_id text, time_created integer, time_updated integer, data text); insert into session values ('ses_a','p',null,'a','${who.home}/work/demo','rehearsal','1',1,1)"); db.close()`
      if (as(who, ['sh', '-c', 'mkdir -p .local/share/opencode && node -e "$0"', make]).status !== 0) broken('no database of an agent')
      const first = snapshot(who)
      const point = (when) => {
        const changed = ofOthers(who, first)
        check(`watch, shared, ${when}: all files of others have the same checksum`, changed.length === 0, changed.map((place) => place.replace(who.home, '~')).join(', '))
      }
      const line = [[command(IKARUS), 'serve', '--port', '6873', '--bind', HERE, '--json'], {}]
      await work(who, 'shared', line)
      await cli(who, IKARUS, 'search', 'rehearsal')
      await wait(3000)
      point('first start')
      for (const word of ['on', 'off']) {
        const answer = await cli(who, IKARUS, 'agent', 'hooks', word)
        if (answer.result?.enabled !== (word === 'on')) broken(`the status of agents did not go ${word}: ${JSON.stringify(answer.error ?? answer.result).slice(0, 200)}`)
        await wait(2500)
        point(`status ${word}`)
      }
      await stop(who)
      // Without an app the command does the same work by itself.
      for (const word of ['on', 'off', 'on']) await cli(who, IKARUS, 'agent', 'hooks', word)
      point('command alone')
      startWatched(who, 'shared', line)
      if (!(await ready(who, IKARUS, 45))) broken('it did not start again')
      await wait(5000)
      point('second start')
      const log = fs.readFileSync(path.join(who.logs, 'shared'), 'utf8')
      const held = [...log.matchAll(/^Ikarus leaves (\S+) as it is/gm)].map((match) => path.basename(match[1]))
      check('watch, shared: writers of Orca came and were held', ['.claude', '.codex', '.gemini'].every((name) => held.some((one) => one.startsWith(name))), `held: ${held.join(', ')}`)
      const refused = log.split('\n').filter((l) => l.includes('EROFS: Ikarus')).length
      check('watch, shared: no writer tries again and again', refused < 60, `${refused} lines`)
      await stop(who)
      // The same step as the button that takes the app away, and then its folders go. It asks again while its terminals end.
      startWatched(who, 'removal', [[...window(IKARUS), `--remote-debugging-port=${9300 + RUN}`], { DISPLAY: shown.display, IKARUS_BIND_ADDRESS: HERE }])
      const away = await inWindow(9300 + RUN, `(async () => { const { getPlan, commitPlan } = window.api.orcaUninstall; let answer = { plan: await getPlan() }; for (let i = 0; i < 4 && answer.status !== 'committed'; i++) answer = await commitPlan(answer.plan.planId); return answer })()`)
      if (away?.status !== 'committed') broken(`the app did not take itself away: ${JSON.stringify(away).slice(0, 300)}`)
      check('watch, shared: the removal leaves the scripts of Orca', away.plan.hookScripts?.state === 'kept-shared', JSON.stringify(away.plan.hookScripts))
      await stop(who)
      for (const folder of ['.config/ikarus-desktop', '.local/share/ikarus-desktop', '.cache/ikarus-desktop', '.ikarus', 'ikarus']) fs.rmSync(path.join(who.home, folder), { recursive: true, force: true })
      point('taken away')
      judge(who, 'shared')
    },
    settings: async () => {
      // Nothing that a user or an agent can set opens the folders of the others.
      const who = account('watch6')
      await orcaWithHooks(who, 6776)
      await stop(who)
      const first = snapshot(who)
      who.traces = []
      for (const folder of ['.ikarus-try', '.claude']) {
        who.traces.push(path.join(who.logs, `settings${who.traces.length}`))
        as(who, [...traced(who.traces.at(-1)), command(IKARUS), 'agent', 'hooks', 'on', '--json'], { ...who.handed, NODE_ENV: 'development', ORCA_DEV: '1', IKARUS_USER_DATA_PATH: path.join(who.home, folder) })
      }
      if (!fs.existsSync(path.join(who.home, '.ikarus-try'))) broken('the command did no work with the other settings')
      fs.rmSync(path.join(who.home, '.ikarus-try'), { recursive: true })
      const changed = ofOthers(who, first)
      check('watch, settings: all files of others have the same checksum', changed.length === 0, changed.join(', '))
      await stop(who)
    },
    dotfiles: async () => {
      // The user keeps settings of agents in a project and links to them. Writers of Orca look up the real place and write there.
      const who = account('watch7')
      await orcaWithHooks(who, 6777)
      await stop(who)
      const kept = [['.claude/settings.json', 'dotfiles/claude-settings.json'], ['.claude.json', 'dotfiles/claude.json'], ['.gemini/config/hooks.json', 'dotfiles/gemini-hooks.json'], ['.codex', 'dotfiles/codex']]
      as(who, ['sh', '-c', `touch .claude.json && [ -s .claude.json ] || echo '{}' > .claude.json; mkdir dotfiles; ${kept.map(([from, to]) => `mv ${from} ${to} && ln -s "$HOME/${to}" ${from}`).join(' && ')}`])
      if (!kept.every(([from, to]) => fs.existsSync(path.join(who.home, to)) && fs.lstatSync(path.join(who.home, from)).isSymbolicLink())) broken('no settings behind links')
      const first = snapshot(who)
      const point = (when) => {
        const changed = ofOthers(who, first)
        check(`watch, dotfiles, ${when}: all files of others have the same checksum`, changed.length === 0, changed.map((place) => place.replace(who.home, '~')).join(', '))
      }
      startWatched(who, 'dotfiles', [[command(IKARUS), 'serve', '--port', '6877', '--bind', HERE, '--json'], {}])
      if (!(await ready(who, IKARUS, 45))) broken('Ikarus did not start')
      await cli(who, IKARUS, 'repo', 'add', '--path', `${who.home}/work/demo`)
      await cli(who, IKARUS, 'worktree', 'create', '--repo', `path:${who.home}/work/demo`, '--name', 'dotfiles-claude', '--agent', 'claude')
      await wait(3000)
      point('first start')
      for (const word of ['on', 'off']) {
        await cli(who, IKARUS, 'agent', 'hooks', word)
        await wait(2500)
        point(`status ${word}`)
      }
      await stop(who)
      for (const word of ['on', 'off']) await cli(who, IKARUS, 'agent', 'hooks', word)
      point('command alone')
      const touched = who.traces
        .flatMap((trace) => [...readWatch(trace, who.home).changed.keys()])
        .filter((place) => place.startsWith(`${who.home}/dotfiles/`))
        // A writer makes a short-lived file beside the settings before it is refused, and takes it away again.
        .filter((place) => !/\/\.[^/]*\.tmp$/.test(place) || fs.existsSync(place))
      check('watch, dotfiles: no file there was opened to write', touched.length === 0, [...new Set(touched)].slice(0, 12).join(', '))
    },
    hears: async () => {
      // Both apps run. Each agent reports through the scripts that Orca wrote, and only the app of its terminal hears it.
      const who = account('watch5')
      await orcaWithHooks(who, 6774)
      as(who, ['touch', 'seen/free'])
      start(who, 'ikarus', [command(IKARUS), 'serve', '--port', '6875', '--bind', HERE, '--json'])
      if (!(await ready(who, IKARUS, 45))) broken('Ikarus did not start')
      await cli(who, IKARUS, 'repo', 'add', '--path', `${who.home}/work/demo`)
      await cli(who, IKARUS, 'agent', 'hooks', 'on')
      for (const agent of Object.keys(AGENTS)) await cli(who, IKARUS, 'worktree', 'create', '--repo', `path:${who.home}/work/demo`, '--name', `hears-${agent}`, '--agent', agent)
      const all = (test) => Object.values(AGENTS).every(test)
      for (let i = 0; i < 40 && !all((program) => fs.existsSync(`${who.home}/seen/${program}`)); i++) await wait(250)
      as(who, ['touch', 'seen/report'])
      for (let i = 0; i < 40 && !all((program) => fs.existsSync(`${who.home}/seen/${program}-reported`)); i++) await wait(250)
      const states = async (programs) => new Map(((await cli(who, programs, 'worktree', 'ps')).result?.worktrees ?? []).flatMap((one) => (one.agents ?? []).map((agent) => [agent.agentType, agent.state])))
      for (let i = 0; i < 20 && (await states(IKARUS)).size < 4; i++) await wait(250)
      const ours = await states(IKARUS)
      await stop(who)
      // Orca shows only terminals that it knows, but it saves every status that reaches it.
      const theirs = savedStatus(path.join(who.home, '.config/orca/agent-hooks/last-status.db'))
      if (savedStatus(path.join(who.home, '.config/ikarus-desktop/agent-hooks/last-status.db')).size + theirs.size === 0) broken('no app saved a status')
      for (const [agent, program] of Object.entries(AGENTS)) {
        const note = fs.existsSync(`${who.home}/seen/${program}-reported`) ? fs.readFileSync(`${who.home}/seen/${program}-reported`, 'utf8').slice(0, 200) : 'no report'
        check(`watch, hears: ${agent} is heard by Ikarus`, ours.get(agent) === 'working', `${ours.get(agent) ?? 'unknown'}, ${note}`)
        check(`watch, hears: ${agent} is not heard by Orca`, !theirs.has(agent), 'Orca saved it')
        const place = path.join(who.home, { claude: '.claude', codex: '.codex', opencode: '.config/opencode', antigravity: '.gemini' }[agent], 'by-agent')
        check(`watch, hears: ${agent} writes into its own folder as before`, fs.existsSync(place) && fs.readFileSync(place, 'utf8') === '', fs.existsSync(place) ? 'it got NODE_OPTIONS' : 'no file')
      }
      const helped = `${who.home}/.codex/by-agent-of-a-helper`
      check('watch, hears: an agent that a helper starts writes there too', fs.existsSync(helped) && fs.readFileSync(helped, 'utf8') === '', fs.existsSync(helped) ? 'it got NODE_OPTIONS' : 'no file')
    },
    chosen: async () => {
      // The user chooses another folder for Ikarus. Program and command must meet there, and the usual one stays away.
      const who = account('watch3')
      who.handed = { IKARUS_USER_DATA_PATH: `${who.home}/mine` }
      const usual = () => ['.config/ikarus-desktop', '.ikarus/orca-runtime.json', '.ikarus/profiles'].filter((place) => fs.existsSync(path.join(who.home, place)))
      const starts = {
        server: [[command(IKARUS), 'serve', '--port', '6872', '--bind', HERE, '--json'], {}],
        window: [window(IKARUS), { DISPLAY: shown.display, IKARUS_BIND_ADDRESS: HERE }]
      }
      for (const [kind, [line, more]] of Object.entries(starts)) {
        start(who, `chosen-${kind}`, line, { ...who.handed, ...more })
        const answers = await ready(who, IKARUS, 30)
        check(`watch, chosen, ${kind}: answers from there`, answers, 'no answer')
        check(`watch, chosen, ${kind}: its files are there`, fs.existsSync(`${who.home}/mine/orca-runtime.json`), 'no file')
        check(`watch, chosen, ${kind}: the usual folder is not used`, usual().length === 0, usual().join(', '))
        if (kind === 'window' && answers) {
          // A title of the user may hold the name of Orca and stays as it is.
          await cli(who, IKARUS, 'repo', 'add', '--path', `${who.home}/work/demo`)
          await cli(who, IKARUS, 'terminal', 'create', '--worktree', `path:${who.home}/work/demo`, '--title', 'Orca Notes')
          const tab = (await cli(who, IKARUS, 'terminal', 'list')).result?.terminals?.find((one) => one.title === 'Orca Notes')?.tabId
          const moved = await cli(who, IKARUS, 'tab', 'move', '--tab', String(tab), '--new-window')
          const names = () => as(who, ['xwininfo', '-root', '-tree', '-display', shown.display]).stdout.split('\n').filter((l) => l.includes('Notes'))
          for (let i = 0; i < 20 && !names().length; i++) await wait(250)
          check('watch, chosen, window: a second window keeps the title and has our name', names().some((l) => /"Orca Notes \S+ Ikarus"/.test(l)), names().join(', ') || JSON.stringify(moved).slice(0, 300))
        }
        await stop(who)
      }
    }
  }
  await Promise.all(chosen(Object.keys(cases)).map((kind) => cases[kind]()))
  shown.close()
}

/** Every place where a program of this account waits for connections, as the system sees it. */
export const sockets = (who) => execFileSync('ss', ['-Hltne'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).split('\n').filter((l) => new RegExp(`uid:${who.uid}\\b`).test(l)).map((l) => l.trim().split(/\s+/)[3])
export const forOthers = (who) => sockets(who).filter((place) => !/^(127\.|\[::1\]|\[::ffff:127\.)/.test(place))
const answersAt = (place) => spawnSync('curl', ['-s', '-o', '/dev/null', '--max-time', '3', `http://${place}/`]).status === 0
const ofOrca = (place) => { const port = Number(place.split(':').at(-1)); return port >= 6768 && port <= 6831 }
async function until(test, seconds = 20) {
  for (let i = 0; i < seconds * 4; i++) {
    if (test()) return true
    await wait(250)
  }
  return false
}

async function port() {
  const number = brand.port
  const net = (...words) => spawnSync('ip', words, { encoding: 'utf8' })
  const lan = `lan${RUN}`
  const tail = `tailscale${RUN}`
  const at = { lan: (n) => `10.77.${RUN}.${n}`, tail: (n) => `100.64.${RUN}.${n}`, own: (n) => `127.77.${RUN}.${n}` }
  const adapter = (name, addresses) => {
    net('link', 'del', name)
    const made = [net('link', 'add', name, 'type', 'dummy'), ...addresses.map((one) => net('addr', 'add', `${one}/32`, 'dev', name)), net('link', 'set', name, 'up')]
    if (made.some((one) => one.status !== 0)) broken(`no adapter ${name}: ${made.map((one) => one.stderr).join(' ')}`)
  }
  const blocker = (host, which) => new Promise((done) => {
    const server = createServer().listen(which, host, () => done(server))
  })
  const said = (who) => fs.readFileSync(path.join(who.logs, 'ikarus'), 'utf8').split('\n').map((l) => l.replace(/^\S+Z /, '')).filter((l) => l.startsWith('Ikarus does not listen'))
  const serve = (...more) => [command(IKARUS), 'serve', '--json', ...more]
  const run = (who, line, more = {}) => start(who, 'ikarus', line, more)
  const isWritten = (name, who, place) => {
    const file = `${who.home}/.config/ikarus-desktop/orca-runtime.json`
    check(name, fs.existsSync(file) && fs.readFileSync(file, 'utf8').includes(place), `no ${place} there`)
  }
  const works = async (name, answers) => check(name, await answers, 'no answer')
  // Also when a run breaks off, because an adapter that stays would spoil the next run.
  process.on('exit', () => [lan, tail].forEach((name) => net('link', 'del', name)))
  // No adapter of the private network at the start.
  net('link', 'del', tail)
  const other = Object.keys(networkInterfaces()).filter((name) => /^tailscale/i.test(name))
  if (other.length && (!ONE || ONE === 'server')) broken(`another run has the adapter ${other.join(', ')}`)
  const shown = screen()
  adapter(lan, [1, 2, 3].map(at.lan))

  /** The address is not there, comes, and everything holds at a second start and after a pairing. */
  async function comes(name, n, line, more, host) {
    const who = account(`port${n}`)
    start(who, 'orca', [command(ORCA), 'serve', '--json', '--bind', at.own(n)])
    if (!(await ready(who, ORCA, 120))) broken('Orca did not start')
    const theirs = sockets(who).filter(ofOrca)
    if (!theirs.length) broken('Orca does not listen')
    const begin = async () => {
      run(who, line, more)
      return ready(who, IKARUS, 45)
    }
    await works(`port, ${name}, no address: the local connection works`, begin())
    await wait(6000)
    check(`port, ${name}, no address: one sentence`, said(who).length === 1 && /because this computer .* right now, and it tries again/.test(said(who)[0]), said(who).join(' | ') || 'nothing')
    check(`port, ${name}, no address: nothing for other computers`, forOthers(who).length === 0, forOthers(who).join(', '))
    return async () => {
      const place = `${host}:${number}`
      const holds = (when) => check(`port, ${name}, ${when}: one address and our port`, forOthers(who).join() === place && answersAt(place), forOthers(who).join(', ') || 'nothing')
      await until(() => forOthers(who).length > 0)
      holds('address there')
      isWritten(`port, ${name}, address there: written down`, who, place)
      const pair = await cli(who, IKARUS, 'pair', '--address', host)
      check(`port, ${name}, paired: the offer names our place`, pair.result?.available === true && JSON.stringify(pair).includes(place), JSON.stringify(pair).slice(0, 300))
      await wait(500)
      holds('paired')
      check(`port, ${name}: no port of Orca taken`, sockets(who).filter(ofOrca).join() === theirs.join(), sockets(who).filter(ofOrca).join(', '))
      await stop(who)
      fs.rmSync(path.join(who.logs, 'ikarus'))
      await works(`port, ${name}, second start: the local connection works`, begin())
      await until(() => forOthers(who).length > 0)
      holds('second start')
      check(`port, ${name}, second start: no sentence`, said(who).length === 0, said(who).join(' | '))
      await stop(who)
    }
  }

  const cases = {
    server: async () => {
      const go = await comes('server', 1, serve(), {}, at.tail(7))
      adapter(tail, [at.tail(7)])
      await go()
      net('link', 'del', tail)
    },
    window: async () => {
      const go = await comes('window', 2, window(IKARUS), { DISPLAY: shown.display, IKARUS_BIND_ADDRESS: at.lan(9) }, at.lan(9))
      net('addr', 'add', `${at.lan(9)}/32`, 'dev', lan)
      await go()
    },
    taken: async () => {
      const who = account('port3')
      const other = await blocker(at.lan(1), number)
      run(who, serve('--bind', at.lan(1)))
      await works('port, taken: the local connection works', ready(who, IKARUS))
      await wait(6000)
      check('port, taken: one sentence', said(who).length === 1 && said(who)[0].includes(`another program uses port ${number} on ${at.lan(1)}, and it tries again`), said(who).join(' | ') || 'nothing')
      check('port, taken: no other port', forOthers(who).length === 0, forOthers(who).join(', '))
      const pair = await cli(who, IKARUS, 'pair')
      check('port, taken: the answer to a pairing says why', pair.result?.available === false && JSON.stringify(pair).includes('another program uses port'), JSON.stringify(pair).slice(0, 300))
      await new Promise((done) => other.close(done))
      await until(() => forOthers(who).length > 0)
      check('port, taken, then free: our port', forOthers(who).join() === `${at.lan(1)}:${number}` && answersAt(`${at.lan(1)}:${number}`), forOthers(who).join(', ') || 'nothing')
      isWritten('port, taken, then free: written down', who, `${at.lan(1)}:${number}`)
      await stop(who)
    },
    strict: async () => {
      const who = account('port4')
      const other = await blocker(at.lan(2), 6877)
      const child = run(who, serve('--bind', at.lan(2), '--port', '6877'))
      await ready(who, IKARUS)
      await wait(6000)
      check('port, strict: the one of --port or none', forOthers(who).length === 0 && said(who).some((l) => l.includes('port 6877')), [...forOthers(who), ...said(who)].join(', '))
      const ended = new Promise((done) => child.on('exit', () => done(true)))
      process.kill(child.pid, 'SIGTERM')
      check('port, strict: stops while it tries', await Promise.race([ended, wait(10000).then(() => false)]), 'still running')
      await new Promise((done) => other.close(done))
      await stop(who)
    },
    managed: async () => {
      const who = account('port5')
      run(who, serve('--bind', at.own(5), '--port', String(number)), { ORCA_ORCAD_MANAGED_ACTIVATION_ROOT: `${who.home}/managed` })
      await ready(who, IKARUS)
      check('port, managed: the port it was given', sockets(who).includes(`${at.own(5)}:${number}`), sockets(who).join(', '))
      await stop(who)
    },
    refused: async () => {
      const wrong = { 'all addresses': ['--bind', '0.0.0.0'], 'all of the new kind': ['--bind', '::'], 'all, written long': ['--bind', '::ffff:0.0.0.0'], 'a public one': ['--bind', '192.0.2.9'], 'the port of Orca': ['--bind', at.own(6), '--port', '6768'] }
      await Promise.all(Object.entries(wrong).map(async ([what, more], n) => {
        const who = account(`port${10 + n}`)
        // Each has a number of its own, so that only our refusal keeps it closed.
        run(who, serve(...(more.includes('--port') ? more : [...more, '--port', String(7000 + RUN * 10 + n)])))
        await works(`port, ${what}: the local connection works`, ready(who, IKARUS))
        await wait(1000)
        check(`port, ${what}: one sentence and no new try`, said(who).length === 1 && !said(who)[0].includes('tries again'), said(who).join(' | ') || 'nothing')
        check(`port, ${what}: nothing for other computers`, forOthers(who).length === 0 && !sockets(who).some(ofOrca), sockets(who).join(', '))
        await stop(who)
      }))
    }
  }
  await Promise.all(chosen(Object.keys(cases)).map((name) => cases[name]()))
  shown.close()
}

/** Both apps run at once, and each call is typed in a terminal of each and in one of neither. */
async function words() {
  const program = process.env.IKARUS_COMMAND
  if (!program || !fs.existsSync(program)) broken('IKARUS_COMMAND names no program')
  if (!fs.existsSync('/usr/bin/orca-ide')) broken('Orca has no /usr/bin/orca-ide here')
  const shown = screen()
  const apps = { orca: ORCA, ikarus: IKARUS }
  /** Each call by its name, with what it has to reach in a terminal of Ikarus, of Orca and of no app. */
  const list = 'terminal list --json'
  const calls = (who) => ({
    'ikarus': [`ikarus ${list}`, 'ikarus', 'refused', 'ikarus'],
    'ikarus app': [`ikarus app ${list}`, 'ikarus', 'refused', 'ikarus'],
    'the full path of ikarus': [`${who.home}/bin/ikarus ${list}`, 'ikarus', 'refused', 'ikarus'],
    'the old name slop': [`${who.home}/bin/slop ${list}`, 'ikarus', 'refused', 'ikarus'],
    'orca': [`orca ${list}`, 'ikarus', 'orca', null],
    'orca-ide': [`orca-ide ${list}`, 'ikarus', 'orca', 'orca'],
    'the full path of Orca': [`/usr/bin/orca-ide ${list}`, 'ikarus', 'orca', 'orca']
  })
  const reached = (text) => (text.includes('unrecognized subcommand') ? 'refused' : ['orca', 'ikarus'].filter((app) => text.includes(`title-of-${app}`)).join('+') || `nothing: ${text.slice(0, 200)}`)
  const more = {
    'a mail': ['ikarus mail check --help', 'ikarus orchestration check'],
    'a wrong word': ['ikarus mail chek', 'Did you mean `ikarus mail check`?'],
    'a wrong second word of the app': ['ikarus terminal lst', 'ikarus terminal list'],
    'an option before the word': ['ikarus --json terminal list', 'The command comes first'],
    'a word of ours': ['ikarus --version', 'ikarus '],
    'a shared word of the app': ['ikarus account list --json', '"ok"']
  }
  const script = (who, app) => {
    const all = { ...Object.fromEntries(Object.entries(calls(who)).map(([name, row]) => [name, row[0]])), ...Object.fromEntries(Object.entries(more).map(([name, row]) => [name, row[0]])) }
    const names = Object.keys(all)
    const text = names.map((name, n) => `timeout 20 ${all[name]} >"$HOME/seen/${app}-${n}" 2>&1 </dev/null; echo "exit $?" >>"$HOME/seen/${app}-${n}"`)
    fs.writeFileSync(`${who.home}/bin/ask-${app}`, `#!/bin/bash\n${text.join('\n')}\ntouch "$HOME/seen/${app}-done"\n`, { mode: 0o755 })
    return names
  }
  const answer = (who, app, n) => fs.readFileSync(`${who.home}/seen/${app}-${n}`, 'utf8')
  const until = async (test, seconds = 60) => {
    for (let i = 0; i < seconds * 2 && !test(); i++) await wait(500)
    return test()
  }
  const run = async (kind) => {
    const who = account(`words${kind}`)
    for (const name of ['ikarus', 'slop']) {
      fs.copyFileSync(program, `${who.home}/bin/${name}`)
      fs.chmodSync(`${who.home}/bin/${name}`, 0o755)
    }
    for (const [n, [app, programs]] of Object.entries(apps).entries()) {
      const line = kind === 'window' ? window(programs) : [command(programs), 'serve', '--port', String(7300 + RUN * 10 + n), '--bind', HERE, '--json']
      start(who, app, line, kind === 'window' ? { DISPLAY: shown.display } : {})
    }
    const up = await Promise.all(Object.values(apps).map((programs) => ready(who, programs, 60)))
    check(`words, ${kind}: both apps run`, up.every(Boolean), up.join())
    const names = script(who, 'nobody')
    for (const [app, programs] of Object.entries(apps)) {
      script(who, app)
      await cli(who, programs, 'repo', 'add', '--path', `${who.home}/work/demo`)
      const made = await cli(who, programs, 'terminal', 'create', '--worktree', `path:${who.home}/work/demo`, '--title', `title-of-${app}`, '--command', `${who.home}/bin/ask-${app}`)
      if (!made.ok) check(`words, ${kind}: a terminal of ${app}`, false, JSON.stringify(made).slice(0, 300))
    }
    await until(() => Object.keys(apps).every((app) => fs.existsSync(`${who.home}/seen/${app}-done`)))
    as(who, [`${who.home}/bin/ask-nobody`], {}, 120000)
    const table = calls(who)
    for (const [column, app] of ['ikarus', 'orca', 'nobody'].entries()) {
      if (!fs.existsSync(`${who.home}/seen/${app}-done`)) {
        check(`words, ${kind}: the terminal of ${app} came to its end`, false)
        continue
      }
      for (const [n, name] of names.entries()) {
        const text = answer(who, app, n)
        if (table[name]) {
          const expected = table[name][column + 1]
          if (expected) check(`words, ${kind}, terminal of ${app}: ${name} reaches ${expected}`, reached(text) === expected, reached(text))
        } else if (app === 'ikarus') check(`words, ${kind}, terminal of ikarus: ${name}`, text.includes(more[name][1]), text.slice(0, 300))
      }
    }
    await stop(who)
  }
  /** Somebody put our program in the place of the app's own, so each call would come back. */
  const circle = async () => {
    const who = account('wordscircle')
    const place = '/opt/Ikarus/resources/bin/orca-ide'
    const kept = `${place}.kept`
    if (fs.existsSync(kept)) broken(`${kept} is left from another run`)
    const inside = { ORCA_CLI_BIN_DIR: path.dirname(place) }
    fs.copyFileSync(program, `${who.home}/bin/ikarus`)
    fs.chmodSync(`${who.home}/bin/ikarus`, 0o755)
    fs.renameSync(place, kept)
    try {
      const ways = {
        'a link to the same file': () => fs.symlinkSync(`${who.home}/bin/ikarus`, place),
        'a copy': () => fs.copyFileSync(program, place),
        'a script that calls it again': () => fs.writeFileSync(place, `#!/bin/sh\n${who.home}/bin/ikarus "$@"\n`),
        'a script that becomes it': () => fs.writeFileSync(place, `#!/bin/sh\nexec ${who.home}/bin/ikarus "$@"\n`)
      }
      for (const [name, put] of Object.entries(ways)) {
        fs.rmSync(place, { force: true })
        put()
        if (!fs.lstatSync(place).isSymbolicLink()) fs.chmodSync(place, 0o755)
        const begun = Date.now()
        const said = as(who, [`${who.home}/bin/ikarus`, 'terminal', 'list'], inside, 10000)
        check(`words, circle: ${name} ends with a sentence`, said.status === 2 && said.stderr.includes('leads back to `ikarus`') && Date.now() - begun < 5000, `${said.status} ${said.signal} ${said.stderr?.slice(0, 200)}`)
      }
    } finally {
      fs.rmSync(place, { force: true })
      fs.renameSync(kept, place)
    }
  }
  /** Two servers of Ikarus as on two computers, the near one paired with the far one. */
  const pair = async () => {
    const [near, far] = ['near', 'far'].map((name) => account(`words${name}`))
    // The marks of a terminal that a server made. Its data folder names the app.
    const inside = (who) => ({ ORCA_CLI_BIN_DIR: path.dirname(command(IKARUS)), ORCA_USER_DATA_PATH: `${who.home}/.config/ikarus-desktop` })
    for (const [n, who] of [near, far].entries()) {
      fs.copyFileSync(program, `${who.home}/bin/ikarus`)
      fs.chmodSync(`${who.home}/bin/ikarus`, 0o755)
      // As a person types it in a terminal of the app.
      who.server = start(who, 'ikarus', [`${who.home}/bin/ikarus`, 'serve', '--port', String(7600 + RUN * 10 + n), '--bind', HERE, '--json'], inside(who)).pid
    }
    const up = await Promise.all([near, far].map((who) => ready(who, IKARUS, 60)))
    check('words, pair: both servers run', up.every(Boolean), up.join())
    const typed = (who, ...args) => {
      const said = as(who, [`${who.home}/bin/ikarus`, ...args], inside(who))
      return said.stdout + said.stderr
    }
    for (const [who, title] of [[near, 'title-of-near'], [far, 'title-of-far']]) {
      typed(who, 'repo', 'add', '--path', `${who.home}/work/demo`, '--json')
      const made = typed(who, 'terminal', 'create', '--worktree', `path:${who.home}/work/demo`, '--title', title, '--json')
      if (!made.includes('"ok": true') && !made.includes('"ok":true')) check(`words, pair: a terminal with ${title}`, false, made.slice(0, 300))
    }
    // The server itself began with the marks of the call. Nothing that it starts may have them, and no terminal.
    // Only its own user may read the environment of a program here.
    const read = `for p in $(pgrep -u ${near.name}); do [ $p = ${near.server} ] || { echo "== $p"; tr '\\0' '\\n' < /proc/$p/environ; }; done 2>/dev/null`
    const environments = as(near, ['sh', '-c', read]).stdout.split(/^== .*$/m).slice(1).map((env) => env.split('\n'))
    const marked = environments.flatMap((env) => env.filter((one) => /^IKARUS_(APP_HOP|TYPED)=/.test(one)))
    check('words, pair: a terminal of the server runs', environments.some((env) => env.some((one) => one.startsWith('ORCA_TERMINAL_HANDLE='))), `${environments.length} programs`)
    check('words, pair: no mark of the call is left in what the server started', marked.length === 0, [...new Set(marked)].join(', '))
    const offer = typed(far, 'pair', '--address', HERE, '--json').match(/[a-z]+:\/\/pair[^"\s]+/)?.[0]
    check('words, pair: the far one gives a code', Boolean(offer))
    if (offer) {
      const added = typed(near, 'environment', 'add', '--name', 'far', '--pairing-code', offer, '--json')
      check('words, pair: the near one takes it', /"ok": ?true/.test(added), added.replaceAll(offer, '<code>').slice(0, 300))
      const titles = (text) => ['near', 'far'].filter((name) => text.includes(`title-of-${name}`)).join('+') || `nothing: ${text.slice(0, 300)}`
      for (const [name, args, expected] of [
        ['a command with the name of the far one', ['terminal', 'list', '--environment', 'far', '--json'], 'far'],
        ['the same behind app', ['app', 'terminal', 'list', '--environment', 'far', '--json'], 'far'],
        ['a command without it', ['terminal', 'list', '--json'], 'near']
      ]) {
        const reached = titles(typed(near, ...args))
        check(`words, pair: ${name} reaches ${expected}`, reached === expected, reached)
      }
    }
    await Promise.all([near, far].map(stop))
  }
  const cases = { server: () => run('server'), window: () => run('window'), pair, circle }
  const named = chosen(Object.keys(cases))
  await Promise.all(named.filter((name) => name !== 'circle').map((name) => cases[name]()))
  // It changes the installed app for a moment, so nothing else may run.
  if (named.includes('circle')) await circle()
  shown.close()
}

// The hour uses the same functions, and then nothing starts here.
if (import.meta.main) {
  const only = process.argv[2]
  if (!{ link, watch, port, words }[only]) broken('usage: node fork/test/rehearsal.mjs link|watch|port|words')
  if (process.getuid() !== 0) broken('runs as root in a container')
  if (spawnSync('curl', ['-sS', '--max-time', '4', 'https://github.com']).status === 0) broken('this container has a way out')
  const begun = Date.now()
  await { link, watch, port, words }[only]()
  console.log(`${lines.length - red} of ${lines.length} ok after ${Math.round((Date.now() - begun) / 1000)} s`)
  process.exit(red ? 1 : 0)
}
