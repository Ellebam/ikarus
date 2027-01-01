// Plants a fault for each check of the calls and expects red. The same checks without a fault are green before this runs.
// In the container of calls.mjs, after the build: node fork/test/calls-faults.mjs
import { spawn } from 'node:child_process'
import { chmodSync, cpSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import path from 'node:path'

const TREE = process.env.IKARUS_TREE ?? '/src/ikarus'
const SERVERS = '/srv/ikarus'
const fork = path.resolve(import.meta.dirname, '..')
const room = mkdtempSync('/tmp/calls-faults-')
chmodSync(room, 0o755) // The programs in it run as the persons of calls.mjs.
let count = 0

/** A copy of our folder with one text changed. */
function copyWith(changes) {
  const to = path.join(room, String(++count), 'fork')
  cpSync(fork, to, { recursive: true })
  for (const [file, from, into] of changes) replace(path.join(to, file), from, into)
  return to
}
function replace(file, from, into) {
  const before = readFileSync(file, 'latin1')
  const after = before.replaceAll(from, into)
  if (after === before) throw new Error(`the fault does not fit: ${from} is not in ${file}`)
  writeFileSync(file, after, 'latin1')
}
function run(words, env = {}) {
  return new Promise((done) => {
    let text = ''
    const child = spawn(process.execPath, ['--disable-warning=ExperimentalWarning', ...words], { env: { ...process.env, ...env } })
    for (const pipe of [child.stdout, child.stderr]) pipe.on('data', (part) => (text += part))
    child.on('exit', (code) => done({ code, text }))
  })
}

const GATE = 'own/src/shared/ikarus/keep-calls-home.ts'
// [what, change in our folder, test, words that the red answer holds]
const small = [
  // The gate has two places for a fetch, the step and the socket below, so a fault has to take both away.
  ['an address is compared by its start only', [[GATE, 'name.endsWith(host.slice(1))', 'name.startsWith(host.slice(2))']], 'keep-calls-home.test.mjs', /by the end of its name/],
  ['fetch goes through', [[GATE, 'if (isOff(address)) throw', 'if (false) throw'], [GATE, 'if (isOff(next)) throw', 'if (false) throw']], 'keep-calls-home.test.mjs', /each way of Node/],
  ['everything is refused', [[GATE, 'const isOff = (address: string): boolean => callIsOff(off, address)', 'const isOff = (_: string): boolean => true']], 'keep-calls-home.test.mjs', /other calls go on/],
  ['only the first address of a call is looked at', [[GATE, 'const isName = (host: unknown): boolean =>', 'const isName = (host: unknown): boolean => !host &&'], [GATE, 'if (isOff(next)) throw', 'if (false) throw']], 'keep-calls-home.test.mjs', /a redirect does not lead/],
  ['git over ssh goes through', [[GATE, '|ssh|git|', '|']], 'keep-calls-home.test.mjs', /by the end of its name/],
  ['a step of a redirect is not looked at', [[GATE, 'if (isOff(next)) throw', 'if (false) throw']], 'keep-calls-home.test.mjs', /a redirect inside an allowed name/],
  ['a worker from a text goes without the gate', [[GATE, 'options?.eval ? gate + text : text', 'text']], 'keep-calls-home.test.mjs', /a worker that is made from a text/],
  ['a row of ours without its variable', [['calls.json', '"word": "allowed"', '"word": "ours"']], 'calls.test.mjs', /one of three words/],
  ['a variable opens it', [[GATE, 'const isOff = (address: string): boolean => callIsOff(off, address)', "const isOff = (address: string): boolean => !Object.keys(process.env).some((name) => /^ORCA_DEV$/.test(name)) && callIsOff(off, address)"]], 'keep-calls-home.test.mjs', /no variable opens it/],
  ['an address in a text is not found', [['test/calls.test.mjs', 'for (const pattern of [whole, bare])', 'for (const pattern of [whole])']], 'calls.test.mjs', /however it is written/],
  ['a row without one of the three words', [['calls.json', '"word": "off"', '"word": "maybe"']], 'calls.test.mjs', /one of three words/]
]

const red = []
const green = []
const judge = (what, { code, text }, words) => (code !== 0 && words.every((word) => word.test(text)) ? red : green).push(what) && console.log(`${code !== 0 && words.every((word) => word.test(text)) ? 'red as it should be' : `NOT SEEN (${words.filter((word) => !word.test(text)).join(' ')})\n${text.slice(-1500)}`}: ${what}`)

const control = await Promise.all(['keep-calls-home.test.mjs', 'calls.test.mjs'].map((file) => run(['--test', path.join(copyWith([]), 'test', file)], { IKARUS_TREE: TREE })))
if (control.some(({ code }) => code !== 0)) throw new Error(`the control is not green\n${control.map(({ text }) => text).join('\n').slice(-3000)}`)
console.log('control green')
await Promise.all(small.map(async ([what, changes, file, word]) => judge(what, await run(['--test', path.join(copyWith(changes), 'test', file)]), [new RegExp(`(✖|not ok).*${word.source}`)])))

// A later release that calls a new place. The tree is a copy of links, and only the changed folder is real.
const later = path.join(room, 'later')
mkdirSync(later)
for (const place of ['src', 'native', 'resources', 'packages']) try { cpSync(path.join(TREE, place), path.join(later, place), { recursive: true }) } catch {}
writeFileSync(path.join(later, 'src/main/new-in-this-release.ts'), "export const ask = () => fetch('https://news.orca-maker.io/v1')\nexport const more = 'https://github.com/stablyai/orca/raw/new-rules.json'\nimport 'node:http2'\n")
judge('a later release calls a new address and uses a new way out', await run(['--test', path.join(fork, 'test/calls.test.mjs')], { IKARUS_TREE: later }), [/news\.orca-maker\.io in src\/main\/new-in-this-release\.ts/, /orca\/raw\/new-rules\.json/, /(✖|not ok).*a way out that the gate/])

// The recorder: one run with three faults, each in a program of its own.
if (!process.argv.includes('small')) {
  const servers = path.join(room, 'servers')
  cpSync(SERVERS, servers, { recursive: true })
  const server = path.join(servers, readdirSync(servers)[0])
  // The gate in the terminal helper loses one address. The others keep it.
  replace(path.join(server, 'orcad/daemon-entry.js'), '*.orca.dev', '*.nope.dev')
  // The server starts only when its version is made from its files.
  const { computeOrcadFullVersion } = await import(path.join(TREE, 'config/scripts/orcad-distribution/server-bundle/orcad-artifact-version.mjs'))
  writeFileSync(path.join(server, 'orcad/.version'), computeOrcadFullVersion(path.join(server, 'orcad'), { target: 'linux-x64-glibc' }))
  const planted = copyWith([
    ['calls.json', '"redirector.gvt1.com"', '"redirector.example.net"'],
    ['calls.json', '"*.gvt1.com"', '"*.example.net"'],
    ['test/calls.mjs', "${call(THEIRS[0])}", 'true']
  ])
  const answer = await run([path.join(planted, 'test/calls.mjs'), 'old-server', 'window'], { IKARUS_SERVER: server })
  judge('the gate of one program lets an address through', answer, [/from inside daemon-entry\.js: fetch https:\/\/probe\.orca\.dev\/ went/, /OFF {2}probe\.orca\.dev {2}by node .*daemon-entry/])
  judge('a call that is not on the list', answer, [/NOT ON THE LIST {2}redirector\.gvt1\.com/])
  judge('the program of a user is stopped', answer, [/agent\.orca\.dev was not called/])
}
rmSync(room, { recursive: true })
console.log(`${red.length} faults red, ${green.length} not seen`)
process.exit(green.length ? 1 : 0)
