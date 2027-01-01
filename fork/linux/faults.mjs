// Shows that each check of service.mjs turns red: takes one change back out of the built package, or sets one step of a case wrong.
// As root in the container of service.mjs: node fork/linux/faults.mjs [words of a name]
import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import { computeOrcadFullVersion } from '/srv/version/config/scripts/orcad-distribution/server-bundle/orcad-artifact-version.mjs'

const PLACE = '/srv/faults'
const SERVER = 'orcad/orcad-server.js'
const HELPER = 'orcad/daemon-entry.js'
const COMMAND = 'orcad/out/cli/index.js'
const BELOW = 'every process of Ikarus lies below its group'
const both = (from, to) => [[SERVER, from, to], [HELPER, from, to]]
const worth = (number) => both(/Math\.max\([\w$]+,Number\(\(0,[\w$]+\.readFileSync\)\(e,"utf8"\)\)\)/, String(number))
/** `ikarus` and `orca` are places in a package with their faults, `plant` is a wrong step, `red` are the checks that must see it. */
const faults = {
  'the service stands beside the group': { run: 'groups', ikarus: [[COMMAND, 'Slice=ikarus.slice', 'Slice=app.slice']], red: [BELOW] },
  'the service has the title of Orca': { run: 'groups', ikarus: [[COMMAND, 'Description=Ikarus server', 'Description=Orca server (orca serve --supervise)']], red: ['a list of services tells both servers apart'] },
  'the file of the service still names Orca': { run: 'groups', ikarus: [[COMMAND, '# Managed by Ikarus (ikarus-serve.service)', '# Managed by Orca (orca-serve.service)']], red: ['the file of the service names its owner'] },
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
  'a new limit starts everything again': { run: 'memory', plant: { also: ['restart', 'ikarus.slice'] }, red: ['a new limit holds at once and no terminal ends'] }
}

const sha = (file) => createHash('sha256').update(fs.readFileSync(file)).digest('hex')
/** Puts a changed text into a file. A text that is not there exactly once stops the run, so no fault is planted into nothing. */
function replace(file, from, to, often = false) {
  const parts = fs.readFileSync(file, 'latin1').split(from)
  if (often ? parts.length < 2 : parts.length !== 2) throw new Error(`${file} has ${parts.length - 1} places with ${from}`)
  fs.writeFileSync(file, parts.join(to), 'latin1')
}
function changed(app, name, places) {
  const folder = `${PLACE}/${name}/${app}`
  fs.mkdirSync(folder, { recursive: true })
  execFileSync('tar', ['-C', folder, '--strip-components=1', '-xf', `/srv/packages/${app}.tar.gz`])
  const chain = [SERVER, 'orcad/orcad-boot.js', 'orcad/orcad.js'].map((file) => path.join(folder, file))
  const known = chain.map(sha)
  const version = () => computeOrcadFullVersion(path.join(folder, 'orcad'), { target: 'linux-x64-glibc' })
  const stated = path.join(folder, 'orcad/.version')
  if (fs.readFileSync(stated, 'utf8').trim() !== version()) throw new Error(`the version of ${app} is made in another way`)
  for (const [file, from, to] of places) replace(path.join(folder, file), from, to)
  // Each start file knows the checksum of the next one.
  for (const at of [0, 1]) if (sha(chain[at]) !== known[at]) replace(chain[at + 1], known[at], sha(chain[at]), true)
  fs.writeFileSync(stated, version())
  const archive = `${PLACE}/${name}/${app}.tar`
  execFileSync('tar', ['-C', path.dirname(folder), '-cf', archive, app])
  fs.rmSync(folder, { recursive: true })
  return archive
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
