// Plants one fault at a time in a copy of the built programs and runs the rehearsal on it: node fork/test/faults.mjs [link, watch or port for one part, or the names of faults]
// Needs the built source in IKARUS_TREE, because a changed server must carry the version made from its files.
// A fault counts only when exactly its own checks turn red, each at the place it was planted.
import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'

const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const { computeOrcadFullVersion } = await import(path.join(tree, 'config/scripts/orcad-distribution/server-bundle/orcad-artifact-version.mjs'))
const base = `/opt/ikarus-faults/${process.pid}`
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
/** Pairs of a place and its fault in the server. Each place must be there. */
const server = (...pairs) => (copy) => {
  for (let i = 0; i < pairs.length; i += 2) {
    if (!replace(path.join(copy.server, 'orcad/orcad-server.js'), pairs[i], pairs[i + 1], false)) throw new Error(`no place for ${pairs[i]}`)
  }
}
/** Changes which calls of the command take the full look. */
const calls = (word) => (copy) => {
  for (const file of ['server', 'app'].map((kind) => path.join(copy[kind], kind === 'app' ? 'resources/app.asar.unpacked/out/shared/ikarus/own-folders.js' : 'orcad/out/cli/index.js'))) {
    if (!replace(file, /(["'`]serve["'`],\s*)(["'`])hooks\2(,\s*["'`]profile["'`])/g, `$1$2${word}$2$3`, false)) throw new Error(`${file} did not take the fault`)
  }
}
/** Every program with this text, in the app and in the server. */
const allWith = (text, from, to) => (copy) => {
  let hits = 0
  for (const folder of [copy.app, copy.server]) for (const file of filesWith(folder, text)) hits += replace(file, from, to, true)
  if (hits < 6) throw new Error(`only ${hits} files took the fault`)
}
const openGuard = allWith('ikarus.keepSharedFiles', /(\.sets\)\s*if\s*\()!(?=Reflect)/g, '$1 ')
const points = ['first start', 'status on', 'status off', 'command alone', 'second start', 'taken away'].map((when) => `watch, shared, ${when}: all files of others have the same checksum`)
const touched = (kind) => `watch, ${kind}: no file touched that Orca and the agents share`
const four = ['claude', 'codex', 'opencode', 'antigravity']
/** The variables that a terminal of Ikarus hands to an agent. */
const terminals = (code) => server(/buildPtyEnv\((\w+)=!1\)\{let/g, `buildPtyEnv($1=!1){${code};let`)
const faults = {
  'the guard is not there': {
    run: ['watch', 'shared'],
    plant: openGuard,
    red: [...points.map((name) => [name, '.codex/config.toml']), [touched('shared'), '/.claude.json'], ['watch, shared: writers of Orca came and were held', 'held:'], ['watch, shared: the removal leaves the scripts of Orca', 'removed'], ['watch, shared: no folder of Orca touched', '/.orca/agent-hooks/']]
  },
  'the guard does not learn where a linked setting lies': {
    run: ['watch', 'dotfiles'],
    plant: allWith('ikarus.keepSharedFiles', /(["'`]realpat)h(["'`],\s*["'`]readlin)k(?=["'`])/g, '$1X$2X'),
    red: [...['first start', 'status on', 'status off', 'command alone'].map((when) => [`watch, dotfiles, ${when}: all files of others have the same checksum`, '~/dotfiles/gemini-hooks.json']), ['watch, dotfiles: no file there was opened to write', '/dotfiles/']],
    exact: true
  },
  'a setting opens the guard': {
    run: ['watch', 'settings'],
    plant: (copy) => {
      if (!replace(path.join(copy.server, 'orcad/out/cli/index.js'), /(\.sets\)\s*if\s*\()!(?=Reflect)/g, '$1process.env.ORCA_DEV!=="1"&&!', false)) throw new Error('no place for the fault')
    },
    red: [['watch, settings: all files of others have the same checksum', '.gemini/config/hooks.json']],
    exact: true
  },
  'the database of an agent is opened the plain way': {
    run: ['watch', 'shared'],
    plant: allWith('ikarus.keepSharedFiles', /((["'`])immutable\2,\s*(["'`]))1(?=\3)/g, '$10'),
    red: [...points.map((name) => [name, 'opencode.db-']), [touched('shared'), 'opencode.db-']],
    exact: true
  },
  'a refused writer tries again and again': {
    run: ['watch', 'shared'],
    plant: before('orcad-server.js', 'setInterval(() => { try { require("node:fs").writeFileSync(process.env.HOME + "/.claude/again", "") } catch (error) { console.error(String(error)) } }, 100).unref()'),
    red: [['watch, shared: no writer tries again and again', 'lines']],
    exact: true
  },
  'the removal takes the scripts of Orca for gone': {
    run: ['watch', 'shared'],
    plant: (copy) => {
      if (!replace(path.join(copy.app, 'resources/app.asar'), /(["'`])kept-shared\1(?=,detail)/g, '$1removed    $1', true)) throw new Error('no place for the fault')
    },
    red: [['watch, shared: the removal leaves the scripts of Orca', 'removed']],
    exact: true
  },
  'another program writes through a link of two steps and cleans up': {
    run: ['watch', 'server'],
    plant: before('orcad-server.js', `process.once("SIGTERM", () => require("node:child_process").spawnSync("sh", ["-c", "cd ~/.ikarus && ln -s ~/.claude one && ln -s one two && : > two/x && rm two/x one two"]))`),
    red: [[touched('server'), '/.claude/x']],
    exact: true
  },
  'the terminals carry the address of Orca': {
    run: ['watch', 'hears'],
    plant: terminals('const place=process.env.HOME+"/.config/orca/agent-hooks/endpoint.env";if(1)return{...Object.fromEntries(require("node:fs").readFileSync(place,"utf8").trim().split("\\n").map(line=>line.split("="))),ORCA_AGENT_HOOK_ENDPOINT:place}'),
    red: four.flatMap((agent) => [[`watch, hears: ${agent} is heard by Ikarus`, 'unknown'], [`watch, hears: ${agent} is not heard by Orca`, 'Orca saved it']]),
    exact: true
  },
  'the guard travels to the agents': {
    run: ['watch', 'hears'],
    plant: before('orcad-server.js', 'process.env.NODE_OPTIONS = "--no-deprecation"'),
    red: [...four.map((agent) => [`watch, hears: ${agent} writes into its own folder as before`, 'it got NODE_OPTIONS']), ['watch, hears: an agent that a helper starts writes there too', 'it got NODE_OPTIONS']],
    exact: true
  },
  'the guard sees the link and goes on': {
    run: ['link', folder],
    // The guard of the files would stop the server too, so here both are open.
    plant: (copy) => {
      everywhere((file) => replace(file, /(start \$\{\w+\.name\} again\.`\)(?:,|;\s*return ))(!0|true)/g, (_, text, yes) => text + (yes === '!0' ? '!1' : '!1  '), true))(copy)
      openGuard(copy)
    },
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
  'all addresses and public ones are taken': {
    run: ['port', 'refused'],
    plant: server(/if\(\w+==="loopback"\)return;let/g, 'return;let', /\|\|(\w+)==="public"\)throw/g, '||$1==="nobody")throw', /(\w+\.listen\(\w+,)this\.host,/g, '$1this.host==="192.0.2.9"?"0.0.0.0":this.host,'),
    red: ['all addresses', 'all of the new kind', 'all, written long', 'a public one'].flatMap((name) => [
      [`port, ${name}: one sentence and no new try`, 'nothing'],
      [`port, ${name}: nothing for other computers`, ':7']
    ]),
    exact: true
  },
  'the ports of Orca are free for all': {
    run: ['port', 'refused'],
    plant: server(/\{first:6768,last:6831\}/g, '{first:1,last:2}'),
    red: [
      ['port, the port of Orca: one sentence and no new try', 'nothing'],
      ['port, the port of Orca: nothing for other computers', ':6768']
    ],
    exact: true
  },
  'a taken port leads to the next one': {
    run: ['port', 'taken'],
    plant: server(/requirePinnedWsPort:(\w+)=!0/g, 'requirePinnedWsPort:$1=!1'),
    red: [
      ['port, taken: one sentence', 'nothing'],
      ['port, taken: no other port', ':6869'],
      ['port, taken: the answer to a pairing says why', 'available":true'],
      ['port, taken, then free: our port', ':6869'],
      ['port, taken, then free: written down', '']
    ],
    exact: true
  },
  'a taken --port leads to the next one': {
    run: ['port', 'strict'],
    plant: server(/requirePinnedWsPort:!0/g, 'requirePinnedWsPort:!1'),
    red: [['port, strict: the one of --port or none', ':6878']],
    exact: true
  },
  'a taken port ends the whole start': {
    run: ['port', 'taken'],
    plant: server(/(first:6768,last:6831\},\w+=)!1/g, '$1!0'),
    red: [['port, taken: the local connection works', '']]
  },
  'the sentence comes again and again': {
    run: ['port', 'taken'],
    plant: server(/return (\w+)!==(\w+)&&\(\2=\1,console\.error/g, 'return ($2=$1,console.error'),
    red: [['port, taken: one sentence', ' | ']],
    exact: true
  },
  'there is no new try': {
    run: ['port', 'taken'],
    plant: server(/\w+\.stopped\|\|\((\w+)\.timer=/g, '!0||($1.timer='),
    red: [
      ['port, taken, then free: our port', 'nothing'],
      ['port, taken, then free: written down', '']
    ],
    exact: true
  },
  'the new address is not written down': {
    run: ['port', 'taken'],
    plant: server(/( listens on \$\{\w+\}\.`\)),\w+\.metadata\.write\(\)/g, '$1'),
    red: [['port, taken, then free: written down', '']],
    exact: true
  },
  'a stop waits for ever for the new try': {
    run: ['port', 'strict'],
    plant: server(/clearTimeout\((\w+)\.timer\),await \1\.running/g, 'await new Promise(()=>{})'),
    red: [['port, strict: stops while it tries', 'still running']],
    exact: true
  },
  'a server on another computer moves its port': {
    run: ['port', 'managed'],
    plant: server(/\{wsPort:(\w+),requirePinnedWsPort:!0,preferPinnedWsPort:!0\}:/g, '{wsPort:$1+32,requirePinnedWsPort:!0,preferPinnedWsPort:!0}:'),
    red: [['port, managed: the port it was given', ':6900']],
    exact: true
  },
  'the command asks for all addresses': {
    run: ['port', 'server'],
    alone: true,
    plant: (copy) => {
      if (!replace(path.join(copy.server, 'orcad/out/cli/index.js'), /\[(\w+)\?\?(\w+)\](\.flatMap\(\w+=>\w+\?\["--bind")/g, '[$1??$2??"0.0.0.0"]$3', false)) throw new Error('no place for the fault')
    },
    red: [
      ['port, server, no address: one sentence', '0.0.0.0 is not one private address'],
      ...['address there', 'paired', 'second start'].map((when) => [`port, server, ${when}: one address and our port`, 'nothing']),
      ['port, server, paired: the offer names our place', 'websocket_unavailable'],
      ['port, server, second start: no sentence', '0.0.0.0']
    ]
  },
  'Orca chooses address and port': {
    run: ['port', 'server'],
    alone: true,
    plant: server(/return \w+\(\w+\)\},networkSources/g, 'return null},networkSources', /first:6768,last:6831/g, 'first:1,last:2', /\|\|(\w+)==="public"\)throw/g, '||$1==="nobody")throw', /wsPort:(\w+)=6868/g, 'wsPort:$1=6770', /if\(\w+==="loopback"\)return;let/g, 'return;let'),
    red: [
      ['port, server, no address: one sentence', 'nothing'],
      ['port, server, address there: one address and our port', 'nothing'],
      ['port, server, paired: one address and our port', '0.0.0.0:6770'],
      ['port, server: no port of Orca taken', ':6770']
    ]
  },
  'the window has another port': {
    run: ['port', 'window'],
    plant: (copy) => {
      if (!replace(path.join(copy.app, 'resources/app.asar'), /=6868(?=,\w+=`127\.0\.0\.1`)/g, '=6867', true)) throw new Error('no place for the fault')
    },
    red: [
      ...['address there', 'paired', 'second start'].map((when) => [`port, window, ${when}: one address and our port`, ':6867']),
      ['port, window, address there: written down', ':6868'],
      ['port, window, paired: the offer names our place', '']
    ],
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
      ['watch, server: all files of others have the same checksum', '/theirs/']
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
      // Our name goes in after the title of the user, so it also changes that one.
      if (!replace(path.join(copy.app, 'resources/app.asar'), /(menu\.windowTitleFormat`.{0,80}?)(\.replace\(`Orca`,`Ikarus`\))(\.replace\(`\{\{title\}\}`,\(\)=>\w+\))/g, '$1$3$2', true)) throw new Error('no place for the fault')
    },
    red: [['watch, chosen, window: a second window keeps the title and has our name', 'Ikarus Notes']],
    exact: true
  },
  'the server touches four places when it stops': {
    run: ['watch', 'server'],
    // Through a shell, because the guard holds the file functions of the server itself.
    plant: before('orcad-server.js', `process.once("SIGTERM", () => require("node:child_process").spawnSync("sh", ["-c", "ln -s ~/.orca ~/.ikarus/later; : > ~/stray; : > ~/.config/orca/planted; cp ~/.config/orca/orca-e2ee-keypair.json ~/.config/ikarus-desktop/orca-e2ee-keypair.json"]))`),
    red: [
      ['watch, server: no link into a folder of Orca', '/.ikarus/later'],
      ['watch, server: no folder of Orca touched', '/.config/orca/planted'],
      ['watch, server: no unknown place touched', '/stray'],
      ['watch, server: a pairing key of our own', 'it is the one of Orca'],
      ['watch, server: all files of others have the same checksum', '/.config/orca/planted']
    ],
    exact: true
  }
}

const wanted = process.argv.slice(2)
const numbers = { link: 1, watch: 40, port: 80 }
for (const name of wanted) if (!numbers[name] && !faults[name]) throw new Error(`no fault has the name ${name}`)
process.on('exit', () => fs.rmSync(base, { recursive: true, force: true }))
let bad = 0
// Each part has numbers of its own, so the three can run side by side.
const first = numbers[wanted[0]] ?? 1
// All are planted before the first one runs, so a fault that finds no place leaves no run behind.
const ready = Object.entries(faults).filter(([name, fault]) => !wanted.length || wanted.includes(name) || wanted.includes(fault.run[0])).map(([name, fault], i) => {
  const copy = { app: `${base}/${i}/app`, server: `${base}/${i}/server` }
  fs.mkdirSync(`${base}/${i}`, { recursive: true })
  execFileSync('cp', ['-al', '/opt/Ikarus', copy.app])
  execFileSync('cp', ['-al', `/srv/ikarus/${serverName}`, copy.server])
  fault.plant(copy)
  seal(copy)
  return { name, fault, copy, i }
})
// Only one run at a time can have the adapter of the private network.
let turn = Promise.resolve()
// Eight at once, because all together need more than the 16 GB of the container, and then the system ends one of them.
const waiting = []
let free = 8
const limited = async (run) => {
  if (free === 0) await new Promise((go) => waiting.push(go))
  else free -= 1
  await run()
  if (waiting.length) waiting.shift()()
  else free += 1
}
const inTurn = (fault, run) => (fault.alone ? (turn = turn.then(() => limited(run))) : limited(run))
await Promise.all(ready.map(({ name, fault, copy, i }) => inTurn(fault, async () => {
  const env = { ...process.env, IKARUS_APP: copy.app, IKARUS_SERVER: copy.server, REHEARSAL_RUN: String(first + i) }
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
})))
process.exit(bad ? 1 : 0)
