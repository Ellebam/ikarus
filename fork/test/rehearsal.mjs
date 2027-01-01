// Starts the built programs in a closed container, as root: node fork/test/rehearsal.mjs link|watch [the one case]
// Expects Orca in /opt/Orca and /srv/orca, Ikarus in /opt/Ikarus and /srv/ikarus. Needs strace, Xvfb and no way out.
import { execFileSync, spawn, spawnSync } from 'node:child_process'
import { createHash, randomUUID } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import { owner, readWatch, traced } from './watch.mjs'

const brand = JSON.parse(fs.readFileSync(new URL('../brand.json', import.meta.url), 'utf8'))
const serverIn = (folder) => path.join(folder, fs.readdirSync(folder).find((name) => name.startsWith('orca-server-')))
const ORCA = { server: serverIn('/srv/orca'), app: '/opt/Orca' }
const IKARUS = { server: process.env.IKARUS_SERVER ?? serverIn('/srv/ikarus'), app: process.env.IKARUS_APP ?? '/opt/Ikarus' }
const AGENTS = { claude: 'claude', codex: 'codex', opencode: 'opencode', antigravity: 'agy' }
// Several runs at once need accounts and ports of their own.
const RUN = Number(process.env.REHEARSAL_RUN ?? 0)
const ONE = process.argv[3]
const SENTENCE = /^Ikarus did not start, because \S.* leads into \S.*, a folder of Orca\. Remove that link and start Ikarus again\.$/
const wait = (ms) => new Promise((done) => setTimeout(done, ms))
const lines = []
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

function account(kind) {
  const name = `${kind}r${RUN}`
  spawnSync('pkill', ['-KILL', '-u', name])
  if (spawnSync('id', [name]).status !== 0) execFileSync('useradd', ['-M', '-s', '/bin/bash', name])
  const home = `/home/${name}`
  const uid = Number(execFileSync('id', ['-u', name], { encoding: 'utf8' }))
  for (const folder of [home, `/tmp/.ikarus-daemon-${uid}`, `/tmp/.orca-daemon-${uid}`, `/tmp/ikarus-clipboard-files-${uid}`]) fs.rmSync(folder, { recursive: true, force: true })
  for (const folder of ['bin', 'seen', 'work/demo', '.claude', '.codex', '.config/opencode', '.gemini']) fs.mkdirSync(path.join(home, folder), { recursive: true })
  fs.writeFileSync(`${home}/.claude/settings.json`, '{}\n')
  for (const file of ['.bashrc', '.profile']) fs.writeFileSync(path.join(home, file), 'PATH=$HOME/bin:$PATH\n')
  for (const program of Object.values(AGENTS)) {
    const script = `#!/bin/sh\n[ "$1" = --version ] && { echo "2.1.300"; exit 0; }\necho "$$" > "$HOME/seen/${program}"\nexec sleep 600\n`
    fs.writeFileSync(`${home}/bin/${program}`, script, { mode: 0o755 })
  }
  execFileSync('chown', ['-R', `${name}:`, home])
  const who = { name, home, uid, logs: fs.mkdtempSync('/tmp/rehearsal-') }
  fs.chmodSync(who.logs, 0o777)
  as(who, ['sh', '-c', 'cd work/demo && git init -q -b main && git -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m a'])
  return who
}

const environment = (who, more = {}) => ({
  HOME: who.home, USER: who.name, LOGNAME: who.name, SHELL: '/bin/bash', LANG: 'C.UTF-8',
  PATH: `${who.home}/bin:/usr/local/bin:/usr/bin:/bin`, ...more
})
const identity = (who) => ({ uid: who.uid, gid: who.uid, cwd: who.home })
function as(who, command, more = {}, timeout = 30000) {
  return spawnSync(command[0], command.slice(1), { ...identity(who), env: environment(who, more), encoding: 'utf8', timeout })
}
function start(who, log, command, more = {}) {
  const out = fs.openSync(path.join(who.logs, log), 'a')
  return spawn(command[0], command.slice(1), { ...identity(who), env: environment(who, more), stdio: ['ignore', out, out], detached: true })
}
const command = (programs) => path.join(programs.server, 'bin/orca-ide')
async function cli(who, programs, ...args) {
  const answer = as(who, [command(programs), ...args, '--json'], programs === IKARUS ? who.handed : {})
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
  spawnSync('pkill', ['-TERM', '-u', who.name])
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
    server: () => [[command(IKARUS), 'serve', '--port', '0', '--bind', '127.0.0.1', '--json']],
    'command of the server': () => [[command(IKARUS), 'status', '--json']],
    'command of the app': () => [[path.join(IKARUS.app, 'resources/bin/orca-ide'), 'status', '--json']],
    'writing command': () => [[command(IKARUS), 'agent', 'hooks', 'off', '--json']],
    window: (shown) => [window(IKARUS), { DISPLAY: shown }],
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
  const serve = () => start(who, 'server', [command(IKARUS), 'serve', '--port', String(6899 + RUN * 10), '--bind', '127.0.0.1', '--json'], who.handed)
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

async function work(who, kind, launch) {
  const trace = path.join(who.logs, `trace-${kind}`)
  const [line, more] = launch
  start(who, kind, [...traced(trace), ...line], { ...who.handed, ...more })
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
  return trace
}

function judge(who, kind, trace) {
  const { programs, changed, links, lost } = readWatch(trace, who.home)
  if (programs.size < 5 || lost) broken(`${kind}: ${programs.size} programs were watched and ${lost} processes lost`)
  const leading = [...links].filter(([, target]) => owner(target, who) === 'orca')
  check(`watch, ${kind}: no link into a folder of Orca`, leading.length === 0, leading.map((l) => l.join(' to ')).join(', '))
  const by = { orca: [], other: [], shared: [], throwaway: [], desktop: [], own: [] }
  for (const [place, line] of changed) by[owner(place, who)].push([place, line])
  check(`watch, ${kind}: no folder of Orca touched`, by.orca.length === 0, by.orca.slice(0, 6).map(([p]) => p).join(', '))
  check(`watch, ${kind}: no unknown place touched`, by.other.length === 0, by.other.slice(0, 12).map(([p]) => p).join(', '))
  console.log(`    ${kind}: ${programs.size} programs, ${by.own.length} own places, ${by.throwaway.length} throwaway`)
  // Files of the agents are the next part of the work. They are named here and do not count as proven.
  for (const [place] of by.shared) console.log(`    OPEN ${kind} touched a file both apps share: ${place.replace(who.home, '~')}`)
}

/** The key of a server opens it for its paired phones, so the two apps must never have the same one. */
function keys(who, kind) {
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
      start(who, 'orca', [command(ORCA), 'serve', '--port', String(6771 + RUN * 10), '--bind', '127.0.0.1', '--json'])
      if (!(await ready(who, ORCA))) broken('Orca did not start')
      await cli(who, ORCA, 'repo', 'add', '--path', `${who.home}/work/demo`)
      await stop(who)
      // Its user also keeps a second Orca in a folder of his own, and Ikarus is started from a terminal of that one.
      if (as(who, ['cp', '-a', '.config/orca', 'theirs']).status !== 0 || !fs.existsSync(`${who.home}/theirs/orca-e2ee-keypair.json`)) broken('no second folder of Orca')
      who.handed = { ORCA_USER_DATA_PATH: `${who.home}/theirs`, ORCA_USER_DATA: `${who.home}/theirs`, ORCA_TERMINAL_HANDLE: 'term_x', ORCA_PANE_KEY: 'x' }
      const before = snapshot(who)
      const trace = await work(who, 'server', [[command(IKARUS), 'serve', '--port', String(6871 + RUN * 10), '--bind', '127.0.0.1', '--json']])
      await stop(who)
      judge(who, 'server', trace)
      keys(who, 'server')
      const changed = differences(before, snapshot(who)).filter((p) => owner(p, who) !== 'shared' && p !== who.home)
      check('watch, server: the files of Orca have the same checksum', changed.filter((p) => owner(p, who) === 'orca').length === 0, changed.join(', '))
    },
    window: async () => {
      // Here Orca runs the whole time beside the window of Ikarus.
      const who = account('watch2')
      start(who, 'orca', [command(ORCA), 'serve', '--port', RUN ? String(6768 + RUN * 10) : '6768', '--bind', '127.0.0.1', '--json'])
      if (!(await ready(who, ORCA))) broken('Orca did not start')
      // Both apps clean up by name in the folder for all programs. What Orca left there a month ago is not ours to delete.
      const left = [`/tmp/orca-clipboard-file-1700000000000-${randomUUID()}`, `/tmp/orca-launch-${randomUUID().slice(0, 8)}.sh`]
      as(who, ['sh', '-c', 'mkdir -m 700 "$0" && echo keep > "$0/a" && echo keep > "$1" && touch -d "30 days ago" "$0/a" "$0" "$1"', ...left])
      const trace = await work(who, 'window', [window(IKARUS), { DISPLAY: shown.display }])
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
      judge(who, 'window', trace)
      keys(who, 'window')
    },
    chosen: async () => {
      // The user chooses another folder for Ikarus. Program and command must meet there, and the usual one stays away.
      const who = account('watch3')
      who.handed = { IKARUS_USER_DATA_PATH: `${who.home}/mine` }
      const usual = () => ['.config/ikarus-desktop', '.ikarus/orca-runtime.json', '.ikarus/profiles'].filter((place) => fs.existsSync(path.join(who.home, place)))
      const starts = {
        server: [[command(IKARUS), 'serve', '--port', String(6872 + RUN * 10), '--bind', '127.0.0.1', '--json'], {}],
        window: [window(IKARUS), { DISPLAY: shown.display }]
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

const only = process.argv[2]
if (!{ link, watch }[only]) broken('usage: node fork/test/rehearsal.mjs link|watch')
if (process.getuid() !== 0) broken('runs as root in a container')
if (spawnSync('curl', ['-sS', '--max-time', '4', 'https://github.com']).status === 0) broken('this container has a way out')
const begun = Date.now()
await { link, watch }[only]()
console.log(`${lines.length - red} of ${lines.length} ok after ${Math.round((Date.now() - begun) / 1000)} s`)
process.exit(red ? 1 : 0)
