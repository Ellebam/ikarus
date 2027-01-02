// Compares what each used command of Orca answers with used-commands.json. Runs in a closed container, as root:
// node fork/test/used-commands.mjs [--program <path of a command>] [--through '<other command, with its first words>'] [--only <words>] [--write]
// --program starts the server and answers. --through gets the same words instead of it. --write records anew.
// "ikarus" in a row of the JSON says where Ikarus shall answer otherwise, why, and the sentence that a person reads.
import { execFileSync, spawn, spawnSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'

const RECORDED = new URL('used-commands.json', import.meta.url)
const USED = 183
const AGENTS = ['claude', 'codex', 'opencode', 'agy']
const AT_ONCE = 8
const LIMIT = 30000

// Each line runs from left to right, all lines run side by side. What one call makes, later calls of its line use.
const LINES = [
  'automations create, automations show, automations edit, automations run, automations runs, automations list, automations remove',
  'google connect, google client import, google status, google default, google bot',
  'orchestration run-current, orchestration run-show, orchestration run-list, orchestration task-create, orchestration task-list, orchestration dispatch, orchestration dispatch-show, orchestration brief, orchestration task-update, orchestration ask, orchestration inbox, orchestration check, orchestration reply, orchestration worker-show, orchestration worker-read, orchestration worker-list, orchestration deny, orchestration send, orchestration request-show, orchestration worker-stop, orchestration worker-release, orchestration gate-create, orchestration gate-list, orchestration gate-resolve, orchestration worker-start, orchestration run-create, orchestration run-use',
  'plugin validate, plugin inspect, plugin types, plugin check, plugin test, plugin dev load, plugin dev reload, plugin dev request, plugin shot, plugin logs, plugin restart, plugin dev unload, plugin install, plugin list, plugin update',
  'repo add, repo list, repo show, project list, project setups, repo hide, project setup-delete',
  'skills list, skills get, skills install, skills installed',
  'terminal create, terminal list, terminal show, terminal send, terminal read, terminal switch, terminal close',
  'worktree create, worktree list, worktree show, worktree set, worktree activate, worktree ps, worktree rm',
  ...[
    'account list, account select, agent hooks status, agent installed, agent launch, agent list, agent models, agent read, agent send, agent show, agent wait, agent-context, artifacts list, auth status',
    'automations trigger-options, automations watch-pr',
    'bot asks, bot chats, bot connectors, bot create, bot google-setup set, bot google-setup show, bot google-setup step, bot item add, bot item cancel, bot item comment, bot item done, bot item link, bot item list, bot item set, bot item show, bot list, bot look-around set, bot memory forget, bot new-chat, bot reply, bot set, bot suggest, bot tools, bot work list',
    'browser check, browser extension list, browser fill, browser identity get, calendar create, calendar get, calendar list',
    'computer capabilities, computer click, computer get-app-state, computer hotkey, computer launch-app, computer list-apps, computer list-windows, computer perform-secondary-action, computer permissions, computer press-key, computer scroll, computer set-value, computer type-text, computer wait',
    'diagnostics memory, docs append, docs read, drive list, drive mkdir, drive read, drive search, drive share, drive upload, emulator devices, emulator list, environment list, environment show, environment status',
    'gmail archive, gmail draft, gmail label, gmail read, gmail search, gmail send, host list, host name, linear issue, linear search, mcp list',
    'pair devices, plugin catalog list, ports, profile state exports, search, serve service status, slack find, speech openai-key status, status, terminal-daemon status, vm recipe doctor',
    'webhooks calls, webhooks list, webhooks show, workspace cleanup preview, workspace cleanup report, workspace cleanup rules, worktree current'
  ].flatMap((some) => some.split(', '))
].map((line) => line.split(', '))

// What an answer makes, by the name that the arguments in the JSON use for it.
const MAKES = {
  'automations create': (r) => ({ automation: r.automation?.id }),
  'orchestration task-create': (r) => ({ task: r.taskId }),
  'orchestration dispatch': (r) => ({ dispatch: r.dispatch?.id }),
  'orchestration gate-create': (r) => ({ gate: r.gateId }),
  'orchestration ask': (r) => ({ question: r.messageId }),
  'terminal create': (r) => ({ made: r.terminal?.handle }),
  'project setups': (r) => ({ setup: r.setups?.find((one) => one.path?.endsWith('/two'))?.id })
}

const broken = (why) => {
  console.log(`BROKEN ${why}`)
  process.exit(3)
}
const wait = (time) => new Promise((done) => setTimeout(done, time))

const { values: asked } = parseArgs({ options: { program: { type: 'string' }, through: { type: 'string' }, only: { type: 'string' }, write: { type: 'boolean' } } })
if (process.getuid() !== 0 || !fs.existsSync('/.dockerenv')) broken('runs as root in a container')
const out = spawnSync('curl', ['-sS', '--max-time', '4', 'https://github.com'])
if (out.error) broken('without curl nobody knows whether this container has a way out')
if (out.status === 0) broken('this container has a way out')
if (asked.write && (asked.program || asked.through)) broken('only the answers of the official server are recorded')
const OFFICIAL = path.join('/srv/orca', fs.readdirSync('/srv/orca').find((name) => name.startsWith('orca-server-')), 'bin/orca-ide')
// The words run in another folder than this program.
const place = (program) => (program?.includes('/') ? path.resolve(program) : program)
const PROGRAM = place(asked.program) ?? OFFICIAL
const [first, ...before] = asked.through?.split(' ') ?? []
const THROUGH = [place(first) ?? PROGRAM, ...before]
for (const file of [PROGRAM, THROUGH[0]]) if (!fs.existsSync(file)) broken(`there is no ${file}`)

const recorded = JSON.parse(fs.readFileSync(RECORDED, 'utf8'))
const all = LINES.flat()
const unknown = [...Object.keys(recorded).filter((words) => !all.includes(words)), ...all.filter((words, n) => !recorded[words] || all.indexOf(words) !== n)]
if (unknown.length || all.length !== USED) broken(`the JSON does not hold exactly the ${USED} commands: ${unknown.join(', ') || all.length}`)
const chosen = (words) => !asked.only || words === asked.only || words.startsWith(`${asked.only} `)
if (!all.some(chosen)) broken(`no command has the words ${asked.only}`)

const user = `w671u${process.pid}`
const home = `/home/${user}`
const address = (net) => `127.${net}.${process.pid >> 8 & 255}.${(process.pid & 255) || 1}`
let uid
process.on('exit', () => {
  if (!uid) return
  spawnSync('pkill', ['-KILL', '-u', user])
  for (let i = 0; i < 50 && spawnSync('pgrep', ['-u', user]).status === 0; i++) spawnSync('sleep', ['0.1'])
  spawnSync('find', ['/tmp', '-xdev', '-depth', '-uid', String(uid), '-delete'])
  spawnSync('userdel', ['-r', user])
})
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.on(signal, () => process.exit(130))

const shell = { HOME: home, USER: user, LOGNAME: user, SHELL: '/bin/bash', LANG: 'C.UTF-8', PATH: `${home}/bin:/usr/local/bin:/usr/bin:/bin` }
const write = (file, text, mode) => {
  fs.mkdirSync(path.dirname(path.join(home, file)), { recursive: true })
  fs.writeFileSync(path.join(home, file), text, { mode })
}

function account() {
  execFileSync('useradd', ['-M', '-s', '/bin/bash', user])
  uid = Number(execFileSync('id', ['-u', user], { encoding: 'utf8' }))
  const agent = fs.readFileSync(new URL('agent.cjs', import.meta.url))
  for (const name of AGENTS) write(`bin/${name}`, agent, 0o755)
  for (const file of ['.bashrc', '.profile']) write(file, 'PATH=$HOME/bin:$PATH\n')
  write('one.txt', 'one\n')
  write('client.json', JSON.stringify({ installed: { client_id: '1-one.apps.googleusercontent.com', client_secret: 'demo', project_id: 'one', redirect_uris: ['http://localhost'] } }))
  write('plugin/main.ts', 'export default {}\n')
  write('plugin/orca-plugin.json', JSON.stringify({ manifestVersion: 2, publisher: 'example', id: 'one', name: 'One', version: '0.1.0', execution: 'data', engines: { orca: '>=1.4.329' }, contributes: {} }))
  write('plugin/one.test.ts', "import test from 'node:test'\ntest('one', () => {})\n")
  write('recipe/orca.yaml', 'environmentRecipes:\n  - id: one\n    name: One\n    create: ./one.sh\n    destroy: none\n')
  write('recipe/one.sh', '#!/bin/sh\n', 0o755)
  write('seen/report', '')
  write('none.jsonl', ['user', 'assistant'].map((role) => JSON.stringify({ type: role, uuid: role, sessionId: 'one', timestamp: '2030-01-01T10:00:00.000Z', message: { role, content: [{ type: 'text', text: 'demo' }] } })).join('\n') + '\n')
  for (const name of ['one', 'two', 'three']) {
    write(`work/${name}/one.txt`, 'one\n')
    execFileSync('sh', ['-c', 'git init -q -b main && git add . && git -c user.name=t -c user.email=t@example.test commit -qm a'], { cwd: `${home}/work/${name}`, env: { ...shell, HOME: '/nowhere' } })
  }
  execFileSync('chown', ['-R', `${user}:`, home])
}

/** Runs one command as the account and gives its end and its text. */
function call(line, { env = shell, cwd = home } = {}) {
  return new Promise((done) => {
    const child = spawn(line[0], line.slice(1), { uid, gid: uid, cwd, env, stdio: ['ignore', 'pipe', 'pipe'] })
    let text = ''
    let aside = ''
    child.stderr.setEncoding('utf8').on('data', (more) => (aside += more))
    child.stdout.setEncoding('utf8').on('data', (more) => (text += more))
    const timer = setTimeout(() => child.kill('SIGKILL'), LIMIT)
    child.on('error', (error) => done({ exit: error.code, text, aside }))
    child.on('close', (exit) => {
      clearTimeout(timer)
      done({ exit: exit ?? 'no end', text, aside })
    })
  })
}
const parsed = (text) => {
  try {
    return JSON.parse(text)
  } catch {
    return undefined
  }
}

/** What stays the same from run to run: the end, the code of an error, the names of the keys. */
function form({ exit, text }) {
  const said = parsed(text)
  const keys = (value) => (Array.isArray(value) ? 'list' : value && typeof value === 'object' ? Object.keys(value).sort() : typeof value)
  if (said === undefined || said === null) return { exit, json: false }
  // A few commands answer without the frame that all others have.
  if (typeof said.ok !== 'boolean' || !('result' in said || 'error' in said)) return { exit, keys: keys(said) }
  return said.ok ? { exit, ok: true, result: keys(said.result) } : { exit, ok: false, error: said.error?.code }
}

/** Starts a server and gives a function that asks it and needs a good answer. */
async function serve(program, net) {
  const file = path.join(home, `server-${net}.log`)
  const log = fs.openSync(file, 'a')
  spawn(program, ['serve', '--port', '0', '--bind', address(net), '--json'], { uid, gid: uid, cwd: home, env: shell, stdio: ['ignore', log, log], detached: true })
  const ask = async (...words) => parsed((await call([program, ...words, '--json'])).text)
  for (let i = 0; !(await ask('status'))?.result?.runtime?.reachable; i++) {
    if (i === 60) broken(`the server did not start: ${fs.readFileSync(file, 'utf8').slice(-600)}`)
    await wait(500)
  }
  return async (...words) => {
    const answer = await ask(...words)
    if (!answer?.ok) broken(`${words.slice(0, 2).join(' ')} did not work: ${JSON.stringify(answer?.error).slice(0, 300)}`)
    return answer.result
  }
}

async function prepare() {
  account()
  // Ikarus leaves the settings of the agents to Orca, so an agent reports only where Orca has put its hooks.
  if (PROGRAM !== OFFICIAL) await (await serve(OFFICIAL, 68))('agent', 'hooks', 'on')
  const need = await serve(PROGRAM, 67)
  const values = { home }
  for (const name of ['one', 'three']) await need('repo', 'add', '--path', `${home}/work/${name}`)
  for (const name of ['terminal', 'other']) values[name] = (await need('terminal', 'create', '--worktree', `path:${home}/work/one`)).terminal.handle
  values.run = (await need('orchestration', 'run-create', '--objective', 'demo', '--from', values.terminal)).runId
  await need('agent', 'hooks', 'on')
  await need('agent', 'launch', '--agent', 'claude', '--worktree', `path:${home}/work/one`, '--surface', 'terminal')
  for (let i = 0; !(values.agent = (await need('agent', 'list')).agents[0]?.orcaSessionId); i++) {
    if (i === 40) broken('the stand-in for an agent did not report')
    await wait(500)
  }
  const env = {}
  for (const name of ['terminal', 'other']) {
    const file = `${home}/seen/env-${name}`
    await need('terminal', 'send', '--terminal', values[name], '--text', `env -0 > ${file}-new && mv ${file}-new ${file}`, '--enter')
    for (let i = 0; !fs.existsSync(file); i++) {
      if (i === 80) broken('a terminal did not run a command')
      await wait(250)
    }
    env[name] = Object.fromEntries(fs.readFileSync(file, 'utf8').split('\0').filter(Boolean).map((one) => [one.slice(0, one.indexOf('=')), one.slice(one.indexOf('=') + 1)]))
  }
  return { values, env }
}

const begun = Date.now()
const { values, env } = await prepare()
const answers = {}
// Only for the eyes of a reader: the texts of Orca do not go into the JSON.
const reasons = {}
const asides = {}
let free = AT_ONCE
async function answer(words) {
  const missing = []
  const args = recorded[words].args.map((one) => one.replace(/\{(\w+)\}/g, (whole, name) => values[name] ?? (missing.push(name), whole)))
  if (missing.length) return { missing: `no ${missing.join(', ')} from the call before` }
  while (free === 0) await wait(20)
  free -= 1
  const said = await call([...THROUGH, ...words.split(' '), ...args, '--json'], { env: env[recorded[words].in ?? 'terminal'], cwd: `${home}/work/one` })
  free += 1
  asides[words] = said.aside
  const { result, error } = parsed(said.text) ?? {}
  if (said.exit === 0) Object.assign(values, MAKES[words]?.(result ?? {}))
  if (error?.message) reasons[words] = ` (${error.message.replace(/\s+/g, ' ').slice(0, 160)})`
  return form(said)
}
await Promise.all(LINES.filter((line) => line.some(chosen)).map(async (line) => {
  for (const words of line.slice(0, line.findLastIndex(chosen) + 1)) answers[words] = await answer(words)
}))

let red = 0
const names = all.filter(chosen).sort()
for (const words of names) {
  const { in: terminal, args, ikarus, ...official } = recorded[words]
  const { why, says, ...otherwise } = (PROGRAM !== OFFICIAL && ikarus) || {}
  const expected = { ...official, ...otherwise }
  const got = answers[words]
  if (asked.write) recorded[words] = { ...(terminal && { in: terminal }), args, ...got, ...(ikarus && { ikarus }) }
  const unsaid = says && !asides[words]?.includes(says.replace('{home}', home))
  const same = !unsaid && JSON.stringify(expected) === JSON.stringify(got)
  if (!same) red += 1
  console.log(same ? `ok  ${words}${why ? ` (wanted in Ikarus: ${why})` : ''}` : `RED ${words}: expected ${JSON.stringify(expected)} got ${JSON.stringify(got)}${reasons[words] ?? ''}${unsaid ? ' without its sentence' : ''}`)
}
const silent = names.filter((words) => answers[words].missing || typeof answers[words].exit !== 'number')
if (asked.write && silent.length) broken(`nothing recorded, no answer from ${silent.join(', ')}`)
if (asked.write) fs.writeFileSync(RECORDED, `{\n${Object.keys(recorded).sort().map((words) => `  ${JSON.stringify(words)}: ${JSON.stringify(recorded[words])}`).join(',\n')}\n}\n`)
console.log(`${names.length - red} of ${names.length} ok after ${Math.round((Date.now() - begun) / 1000)} s${asked.write ? ', recorded anew' : ''}`)
process.exit(red && !asked.write ? 1 : 0)
