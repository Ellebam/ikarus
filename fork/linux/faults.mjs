// Shows that each check of service.mjs turns red: takes one change back out of the built package, or sets one step of a case wrong.
// As root in the container of service.mjs: node fork/linux/faults.mjs [words of a name]
import { spawn } from 'node:child_process'
import fs from 'node:fs'
import { changed, PLACE, SERVER } from './package.mjs'

const HELPER = 'orcad/daemon-entry.js'
const COMMAND = 'orcad/out/cli/index.js'
const BELOW = 'every process of Ikarus lies below its group'
const both = (from, to) => [[SERVER, from, to], [HELPER, from, to]]
const noMove = [[SERVER, String.raw`/^\.ho-([0-9a-f]{8})\.(?:pid|tok|sock)$/`, String.raw`/^\.no-([0-9a-f]{8})\.(?:pid|tok|sock)$/`]]
const worth = (number) => both(/Math\.max\([\w$]+,Number\(\(0,[\w$]+\.readFileSync\)\(e,"utf8"\)\)\)/, String(number))
/** `ikarus` and `orca` are places in a package with their faults, `plant` is a wrong step, `red` are the checks that must see it. */
const faults = {
  'the service stands beside the group': { run: 'groups', ikarus: [[COMMAND, 'Slice=ikarus.slice', 'Slice=app.slice']], red: [BELOW] },
  'the service has the title of Orca': { run: 'groups', ikarus: [[COMMAND, 'Description=Ikarus server\n', 'Description=Orca server (orca serve --supervise)\n']], red: ['a list of services tells both servers apart'] },
  'the file of the service still names Orca': { run: 'groups', ikarus: [[COMMAND, '# Managed by Ikarus (ikarus-serve.service)', '# Managed by Orca (orca-serve.service)']], red: ['the file of the service names its owner'] },
  'the server does not name the release': { run: 'groups', ikarus: [[SERVER, 'Made from Orca ', 'Made from ']], red: ['the log of the server says what it was made of'] },
  'the helper of the terminals stands beside the group': { run: 'groups', ikarus: [[SERVER, '--slice=ikarus.slice', '--slice=app.slice']], red: [BELOW] },
  'the host of a terminal stands beside the group': { run: 'groups', ikarus: [[HELPER, '--slice=ikarus.slice', '--slice=app.slice']], red: [BELOW] },
  'the terminals keep the group of Orca': { run: 'groups', ikarus: both('ikarus-ptys_', 'orca_ptys_'), red: [BELOW, 'the terminal has a group of its own'] },
  'Orca lies in the group of Ikarus': { run: 'groups', orca: both('orca_ptys_', 'ikarus-ptys_'), red: ['no process of Orca lies there'] },
  'a terminal is worth as much as the server': { run: 'groups', ikarus: worth(200), red: ['a terminal is stopped before the server'] },
  'the distance is too small for a small limit': { run: 'memory', ikarus: worth(500), red: ['many: ikarus goes on with the same processes'] },
  'the limit also holds Orca': { run: 'memory', ikarus: worth(200), orca: [[COMMAND, 'TasksMax=infinity\n', 'TasksMax=infinity\nSlice=ikarus.slice\n']], red: ['many: orca goes on with the same processes'] },
  'another program lies below the limit': { run: 'memory', plant: { other: ['--slice=ikarus.slice', '--property=OOMScoreAdjust=1000'] }, red: ['many: other goes on with the same processes'] },
  'a stopped agent ends its whole service': { run: 'memory', ikarus: [[COMMAND, 'OOMPolicy=continue', 'OOMPolicy=stop']], red: ['an agent inside the service is stopped and the service goes on'] },
  'an agent of the server weighs as much as the server': { run: 'memory', ikarus: [[SERVER, /return [\w$]+\?(?=\{\.\.\.e,program:[\w$]+,args:\[\.\.\.)/, 'return false?']], red: ['an agent inside the service is stopped and the service goes on'] },
  'a stopped program ends its whole terminal': { run: 'memory', ikarus: both('OOMPolicy=continue', 'OOMPolicy=stop'), red: ['many: its terminal goes on', 'many: the other terminals go on'] },
  'the limit is there from the start': { run: 'memory', plant: { first: '1G' }, red: ['without a limit the same program takes what it wants'] },
  'the limit is too wide': { run: 'memory', plant: { limit: 20 }, red: ['one: the system stopped some of them', 'many: the system stopped some of them'] },
  'the wish for the programs gets lost': { run: 'programs', plant: { unasked: true }, red: ['each program that can be signed-out says so', 'each program that can be expired says so', 'each program that can be ready says so'] },
  'the programs keep their way out': { run: 'programs', ikarus: [[SERVER, '="http://127.0.0.1:1",', '="http://127.0.0.1:2",']], red: ['each program that can be ready says so'] },
  'the next start does not finish the move of the terminals': { run: 'killed-update', ikarus: noMove, plant: { next: noMove }, red: ['killed when the terminals have moved to the new helper, the terminal still takes text'] },
  'the server lists no agents': { run: 'chats', ikarus: [[SERVER, 'name:"agent.list"', 'name:"agent.lost"']], red: ['it is not taken away while an agent works in a chat', 'an update goes on, and so does an agent beside the server'] },
  'the server does not say what a new start ends': { run: 'chats-inside', plant: { inside: [[SERVER, 'name:"updater.restartImpact"', 'name:"updater.restartLost"']] }, red: ['no update while it would end an agent in the group of the server'] },
  'a new limit starts everything again': { run: 'memory', plant: { also: ['restart', 'ikarus.slice'] }, red: ['a new limit holds at once and no terminal ends'] }
}

const words = process.argv.slice(2).join(' ')
const chosen = Object.entries(faults).filter(([name]) => name.includes(words))
if (!chosen.length) throw new Error(`no fault has the words ${words}`)
let bad = 0
async function one([name, fault]) {
  const short = `fault-${Object.keys(faults).indexOf(name)}`
  const plant = { account: short, ...fault.plant }
  for (const app of ['ikarus', 'orca']) if (fault[app]) plant[app] = changed(app, short, fault[app])
  const child = spawn(process.execPath, [new URL('service.mjs', import.meta.url).pathname, fault.run], { env: { ...process.env, PLANT: JSON.stringify(plant) }, stdio: ['ignore', 'pipe', 'inherit'] })
  let out = ''
  child.stdout.on('data', (part) => (out += part))
  const code = await new Promise((done) => child.on('exit', done))
  const lines = out.split('\n').filter((line) => /^(RED|BROKEN) /.test(line))
  const missing = fault.red.filter((check) => !lines.some((line) => line.startsWith(`RED ${fault.run}: ${check}`)))
  const ok = code === 1 && missing.length === 0
  if (!ok) bad++
  // A case that did not get as far as its checks says why in all its lines.
  if (code !== 0 && code !== 1) console.log(out)
  console.log([`${ok ? 'ok ' : 'BAD'} ${name}`, ...missing.map((check) => `    stayed green: ${check}`), ...lines.map((line) => `    ${line.slice(0, 200)}`)].join('\n'))
  for (const word of ['disable-linger', 'terminate-user']) await new Promise((done) => spawn('loginctl', [word, short]).on('exit', done))
  fs.rmSync(`${PLACE}/${short}`, { recursive: true, force: true })
}
// Three at once, because a case takes up to 3 GB.
const queue = chosen.map((entry) => () => one(entry))
await Promise.all([1, 2, 3].map(async () => {
  while (queue.length) await queue.shift()()
}))
console.log(bad ? `${bad} faults were not seen` : `all ${chosen.length} faults were seen`)
process.exitCode = bad ? 1 : 0
