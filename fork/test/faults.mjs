// Plants one fault at a time in a copy of the built programs and runs the rehearsal on it: node fork/test/faults.mjs [the one fault]
// Needs the built source in IKARUS_TREE, because a changed server must carry the version made from its files.
// A fault counts only when exactly its own checks turn red, each at the place it was planted.
import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'

const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const { computeOrcadFullVersion } = await import(path.join(tree, 'config/scripts/orcad-distribution/server-bundle/orcad-artifact-version.mjs'))
const base = '/opt/ikarus-faults'
const serverName = fs.readdirSync('/srv/ikarus').find((name) => name.startsWith('orca-server-'))
const sha = (bytes) => createHash('sha256').update(bytes).digest('hex')

/** The copy shares its files with the original, so a changed file is always written new and never in place. */
function write(file, bytes) {
  const mode = fs.statSync(file).mode
  fs.writeFileSync(`${file}.new`, bytes, { mode })
  fs.renameSync(`${file}.new`, file)
}
function replace(file, from, to, sameLength) {
  const old = fs.readFileSync(file, 'latin1')
  const fresh = old.replaceAll(from, to)
  if (fresh === old) return 0
  if (sameLength && fresh.length !== old.length) throw new Error(`${file} changed its length`)
  write(file, Buffer.from(fresh, 'latin1'))
  return 1
}
const filesWith = (folder, text) => execFileSync('grep', ['-rlF', text, folder], { encoding: 'utf8' }).trim().split('\n')
/** The server starts only files with the checksum it knows. */
function seal(copy) {
  const folder = path.join(copy.server, 'orcad')
  for (const [inner, outer] of [['orcad-server.js', 'orcad-boot.js'], ['orcad-boot.js', 'orcad.js']]) {
    const known = sha(fs.readFileSync(path.join('/srv/ikarus', serverName, 'orcad', inner)))
    replace(path.join(folder, outer), known, sha(fs.readFileSync(path.join(folder, inner))), true)
  }
  write(path.join(folder, '.version'), computeOrcadFullVersion(folder, { target: 'linux-x64-glibc' }))
}
const everywhere = (change) => (copy) => {
  let hits = 0
  for (const folder of [copy.app, copy.server]) for (const file of filesWith(folder, 'Remove that link')) hits += change(file)
  if (hits < 6) throw new Error(`only ${hits} files took the fault`)
}
const before = (name, code) => (copy) => {
  const file = path.join(copy.server, 'orcad', name)
  const [, first, rest] = /^(#!.*\n)?([^]*)$/.exec(fs.readFileSync(file, 'latin1'))
  write(file, Buffer.from(`${first ?? ''}${code};\n${rest}`, 'latin1'))
}

const seven = ['server', 'command of the server', 'command of the app', 'writing command', 'window', 'terminal helper', 'second terminal helper']
const folder = 'the data folder'
const far = 'a folder far below'
/** Changes which calls of the command take the full look. */
const calls = (word) => (copy) => {
  for (const file of ['server', 'app'].map((kind) => path.join(copy[kind], kind === 'app' ? 'resources/app.asar.unpacked/out/shared/ikarus/own-folders.js' : 'orcad/out/cli/index.js'))) {
    if (!replace(file, /(["'`]serve["'`],\s*)(["'`])hooks\2(,\s*["'`]profile["'`])/g, `$1$2${word}$2$3`, false)) throw new Error(`${file} did not take the fault`)
  }
}
const faults = {
  'the guard sees the link and goes on': {
    run: ['link', folder],
    plant: everywhere((file) => replace(file, /(start \$\{\w+\.name\} again\.`\)(?:,|;\s*return ))(!0|true)/g, (_, text, yes) => text + (yes === '!0' ? '!1' : '!1  '), true)),
    red: seven.map((name) => [`link, ${folder}, ${name}: refused`, 'ended with'])
  },
  'the sentence is another one': {
    run: ['link', folder],
    plant: everywhere((file) => replace(file, 'Remove that link', 'Remove this link', true)),
    red: seven.map((name) => [`link, ${folder}, ${name}: one sentence`, '0 sentences']),
    exact: true
  },
  'the command starts a program from the folder before it looks': {
    run: ['link', folder],
    plant: (copy) => {
      if (!replace(path.join(copy.app, 'resources/bin/orca-ide'), 'AOT_CANDIDATES+=("")', 'AOT_CANDIDATES+=("$HOME/.config/ikarus-desktop")', false)) throw new Error('no place for the fault')
    },
    red: [
      [`link, ${folder}, command of the app: refused`, 'ended with 0'],
      [`link, ${folder}, command of the app: one sentence`, '0 sentences'],
      [`link, ${folder}, command of the app: nothing written before`, '/early'],
      [`link, ${folder}: the files of Orca are unchanged`, '/early']
    ],
    exact: true
  },
  'the command writes before it looks': {
    run: ['link', folder],
    plant: before('out/cli/index.js', 'require("node:fs").writeFileSync(process.env.HOME + "/early", "")'),
    red: [
      ...['server', 'command of the server', 'writing command'].map((name) => [`link, ${folder}, ${name}: nothing written before`, '/early']),
      [`link, ${folder}: the files of Orca are unchanged`, '/early']
    ],
    exact: true
  },
  'the command walks all folders again': {
    run: ['link', far],
    plant: calls('hooks$2,$2status'),
    red: [
      ...['server', 'app'].map((name) => [`link, ${far}, command of the ${name}: answers without a walk`, 'ended with 78'])
    ],
    exact: true
  },
  'a command that writes below looks only at the top': {
    run: ['link', far],
    plant: calls('none'),
    red: [[`link, ${far}, writing command: refused`, 'ended with']]
  },
  'our own links to the agents lock us out': {
    run: ['link', 'control'],
    plant: everywhere((file) => replace(file, 'skills|plugins?|rules', 'skills|pluginz?|rules', true)),
    red: [['link, control: the server starts again with its own links', 'plugins/one.js leads into']],
    exact: true
  },
  'our own link goes straight to where the one of the user leads': {
    run: ['link', 'control'],
    plant: (copy) => {
      const file = path.join(copy.server, 'orcad/orcad-server.js')
if (!replace(file, /(let \w+=\w+)&&process\.platform===(["'`])win32\2(\?\(0,\w+\.realpathSync\)\((\w+)\):\4,)/g, '$1$3', false)) throw new Error('no place for the fault')
    },
    red: [['link, control: the server starts again with its own links', 'plugins/one.js leads into']],
    exact: true
  },
  'the terminal helper uses the folder of Orca': {
    run: ['watch', 'server'],
    plant: (copy) => {
      for (const name of ['orcad-server.js', 'daemon-entry.js']) {
        if (!replace(path.join(copy.server, 'orcad', name), '"/tmp/.ikarus-daemon-"', '"/tmp/.orca-daemon-"', false)) throw new Error(`${name} did not take the fault`)
      }
    },
    red: [['watch, server: no folder of Orca touched', '/tmp/.orca-daemon-']],
    exact: true
  },
  'a folder handed down by a terminal counts': {
    run: ['watch', 'server'],
    plant: (copy) => {
      let hits = 0
      for (const file of filesWith(path.join(copy.server, 'orcad'), 'ORCA_DEV_USER_DATA_PATH')) {
        hits += replace(file, /\[\s*["']ORCA_USER_DATA_PATH["'],\s*["']ORCA_USER_DATA["'],\s*["']ORCA_DEV_USER_DATA_PATH["']\s*\]/g, '[]', false)
      }
      if (hits !== 4) throw new Error(`${hits} files took the fault`)
    },
    red: [
      ['watch, server: workspaces in our own folder', '/orca/workspaces/'],
      ['watch, server: no folder of Orca touched', '/theirs/'],
      ['watch, server: a pairing key of our own', 'no key'],
      ['watch, server: the files of Orca have the same checksum', '/theirs/']
    ],
    exact: true
  },
  'the window has the name of Orca': {
    run: ['watch', 'window'],
    plant: (copy) => {
      if (!replace(path.join(copy.app, 'resources/app.asar'), /(\?|,)`Ikarus`(:|\]\])/g, '$1`Orca`  $2', true)) throw new Error('no title')
    },
    red: [['watch, window: has our name', 'Orca']],
    exact: true
  },
  'the window cleans up by the name of Orca': {
    run: ['watch', 'window'],
    plant: (copy) => {
      if (!replace(path.join(copy.app, 'resources/app.asar'), /(=\s*)([`'"])ikarus-clipboard-file-\2/g, '$1$2orca-clipboard-file-$2  ', true)) throw new Error('no place for the fault')
    },
    red: [
      ['watch, window: old files of Orca are still there', '/tmp/orca-clipboard-file-'],
      ['watch, window: no unknown place touched', '/tmp/orca-clipboard-file-']
    ],
    exact: true
  },
  'the window does not take the chosen folder': {
    run: ['watch', 'chosen'],
    plant: (copy) => {
      if (!replace(path.join(copy.app, 'resources/app.asar'), "if (process.env.IKARUS_USER_DATA_PATH) require('electron')", "if (process.env.IKARUS_USER_DATA_NONE) require('electron')", true)) throw new Error('no place for the fault')
    },
    red: [
      ['watch, chosen, window: answers from there', 'no answer'],
      ['watch, chosen, window: its files are there', 'no file'],
      ['watch, chosen, window: the usual folder is not used', '.config/ikarus-desktop']
    ],
    exact: true
  },
  'a second window changes the title of the user': {
    run: ['watch', 'chosen'],
    plant: (copy) => {
      if (!replace(path.join(copy.app, 'resources/app.asar'), /(menu\.windowTitleFormat`.{0,80}?)(\.replace\(`Orca`,`Ikarus`\))/g, (_, text, cut) => text + ' '.repeat(cut.length), true)) throw new Error('no place for the fault')
    },
    red: [['watch, chosen, window: a second window keeps the title and has our name', 'Orca Notes']],
    exact: true
  },
  'the server touches four places when it stops': {
    run: ['watch', 'server'],
    plant: before('orcad-server.js', `process.once("SIGTERM", () => { const fs = require("node:fs"), home = process.env.HOME; fs.symlinkSync(home + "/.orca", home + "/.ikarus/later"); fs.writeFileSync(home + "/stray", ""); fs.writeFileSync(home + "/.config/orca/planted", ""); fs.copyFileSync(home + "/.config/orca/orca-e2ee-keypair.json", home + "/.config/ikarus-desktop/orca-e2ee-keypair.json") })`),
    red: [
      ['watch, server: no link into a folder of Orca', '/.ikarus/later'],
      ['watch, server: no folder of Orca touched', '/.config/orca/planted'],
      ['watch, server: no unknown place touched', '/stray'],
      ['watch, server: a pairing key of our own', 'it is the one of Orca'],
      ['watch, server: the files of Orca have the same checksum', '/.config/orca/planted']
    ],
    exact: true
  }
}

if (process.argv[2] && !faults[process.argv[2]]) throw new Error(`no fault has the name ${process.argv[2]}`)
fs.rmSync(base, { recursive: true, force: true })
let bad = 0
// All are planted before the first one runs, so a fault that finds no place leaves no run behind.
const ready = Object.entries(faults).filter(([name]) => !process.argv[2] || name === process.argv[2]).map(([name, fault], i) => {
  const copy = { app: `${base}/${i}/app`, server: `${base}/${i}/server` }
  fs.mkdirSync(`${base}/${i}`, { recursive: true })
  execFileSync('cp', ['-al', '/opt/Ikarus', copy.app])
  execFileSync('cp', ['-al', `/srv/ikarus/${serverName}`, copy.server])
  fault.plant(copy)
  seal(copy)
  return { name, fault, copy, i }
})
await Promise.all(ready.map(async ({ name, fault, copy, i }) => {
  const env = { ...process.env, IKARUS_APP: copy.app, IKARUS_SERVER: copy.server, REHEARSAL_RUN: String(i + 1) }
  const child = spawn(process.execPath, [new URL('rehearsal.mjs', import.meta.url).pathname, ...fault.run], { env, stdio: ['ignore', 'pipe', 'inherit'] })
  let out = ''
  child.stdout.on('data', (part) => (out += part))
  const code = await new Promise((done) => child.on('exit', done))
  const red = out.split('\n').filter((line) => line.startsWith('RED '))
  const missing = fault.red.filter(([check, place]) => !red.some((line) => line.startsWith(`RED ${check}:`) && line.includes(place)))
  const extra = fault.exact ? red.filter((line) => !fault.red.some(([check]) => line.startsWith(`RED ${check}:`))) : []
  const ok = code === 1 && !missing.length && !extra.length
  if (!ok) bad++
  console.log(`${ok ? 'ok ' : 'BAD'} ${name}: ${red.length} red${code === 3 ? `, ${out.split('\n').find((l) => l.startsWith('BROKEN'))}` : ''}`)
  for (const [check] of missing) console.log(`    stayed green: ${check}`)
  if (!ok) for (const line of red) console.log(`    was red: ${line.slice(0, 300)}`)
  for (const line of extra) console.log(`    also red: ${line}`)
  if (ok) for (const line of red) console.log(`    ${line.slice(0, 220)}`)
}))
fs.rmSync(base, { recursive: true, force: true })
process.exit(bad ? 1 : 0)
