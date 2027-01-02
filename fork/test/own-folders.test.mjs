import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import test, { after } from 'node:test'
import { looksQuickly, refuseForeignFolders } from '../own/src/shared/ikarus/own-folders.ts'

const brand = JSON.parse(fs.readFileSync(new URL('../brand.json', import.meta.url), 'utf8'))

function home(platform = 'linux') {
  const root = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'ikarus-own-')))
  after(() => fs.rmSync(root, { recursive: true }))
  const base = platform === 'darwin' ? 'Library/Application Support' : '.config'
  for (const folder of [`${base}/orca/profiles`, `${base}/ikarus-desktop/a/b`, '.orca', '.ikarus', 'elsewhere']) {
    fs.mkdirSync(path.join(root, folder), { recursive: true })
  }
  const run = (env = {}, argv = [], more = {}) => {
    const said = []
    const proc = { env: { ...env }, argv, platform, getuid: () => 4711 }
    const refused = refuseForeignFolders(brand, { fs, path, homedir: () => root, proc, say: (text) => said.push(text), ...more })
    return { refused, said, env: proc.env }
  }
  return { root, base, run, at: (...parts) => path.join(root, ...parts) }
}

for (const platform of ['linux', 'darwin']) {
  test(`${platform}: clean folders start and nothing is said`, () => {
    assert.deepEqual(home(platform).run(), { refused: false, said: [], env: {} })
  })

  test(`${platform}: the data folder itself is a link into a folder of Orca`, () => {
    const h = home(platform)
    fs.rmSync(h.at(h.base, 'ikarus-desktop'), { recursive: true })
    fs.symlinkSync(h.at(h.base, 'orca'), h.at(h.base, 'ikarus-desktop'))
    const { refused, said } = h.run()
    assert.equal(refused, true)
    assert.equal(said.length, 1)
    assert.match(said[0], /^Ikarus did not start, because .*ikarus-desktop leads into .*orca, a folder of Orca\. Remove that link and start Ikarus again\.$/)
  })

  test(`${platform}: a link deep below leads into a folder of Orca`, () => {
    const h = home(platform)
    fs.symlinkSync(h.at(h.base, 'orca', 'profiles'), h.at(h.base, 'ikarus-desktop/a/b/profiles'))
    assert.equal(h.run().refused, true)
  })

  test(`${platform}: a link to a file of Orca that is not there yet`, () => {
    const h = home(platform)
    fs.symlinkSync('../.orca/later.json', h.at('.ikarus/settings.json'))
    assert.equal(h.run().refused, true)
  })
}

test('a link over a second link leads into a folder of Orca', () => {
  const h = home()
  fs.symlinkSync(h.at('.orca'), h.at('elsewhere/step'))
  fs.symlinkSync(h.at('elsewhere/step'), h.at('.ikarus/bots'))
  assert.equal(h.run().refused, true)
})

test('the folder of Orca is itself a link, and ours leads to the same place', () => {
  const h = home()
  fs.rmdirSync(h.at('.orca'))
  fs.symlinkSync(h.at('elsewhere'), h.at('.orca'))
  fs.symlinkSync(h.at('elsewhere'), h.at('.ikarus/bots'))
  assert.equal(h.run().refused, true)
})

test('a link that leads above the folders of Orca', () => {
  const h = home()
  fs.symlinkSync(h.at('.config'), h.at('.ikarus/all'))
  assert.equal(h.run().refused, true)
})

test('links to other places stay allowed', () => {
  const h = home()
  fs.symlinkSync(h.at('elsewhere'), h.at('.ikarus/bots'))
  fs.symlinkSync(h.at('nowhere'), h.at('.ikarus/gone'))
  fs.mkdirSync(h.at('.config/orca-notes'))
  fs.symlinkSync(h.at('.config/orca-notes'), h.at('.ikarus/notes'))
  assert.equal(h.run().refused, false)
})

test('a loop of links does not hang and does not count', () => {
  const h = home()
  fs.symlinkSync(h.at('.ikarus/one'), h.at('.ikarus/two'))
  fs.symlinkSync(h.at('.ikarus/two'), h.at('.ikarus/one'))
  assert.equal(h.run().refused, false)
})

test('a folder handed down by a terminal of Orca is dropped', () => {
  const h = home()
  const { refused, env } = h.run({
    ORCA_USER_DATA_PATH: h.at('.config/orca'),
    ORCA_USER_DATA: h.at('.orca'),
    ORCA_CLI_COMMAND: '/opt/Orca/resources/bin/orca-ide',
    PATH: '/bin'
  })
  assert.equal(refused, false)
  assert.deepEqual(env, { ORCA_CLI_COMMAND: '/opt/Orca/resources/bin/orca-ide', PATH: '/bin' })
})

test('an unknown folder handed down may be one that the user chose for Orca, so it is dropped', () => {
  const h = home()
  const env = { ORCA_USER_DATA_PATH: h.at('elsewhere'), ORCA_USER_DATA: h.at('elsewhere/a'), ORCA_DEV_USER_DATA_PATH: h.at('.ikarusx') }
  assert.deepEqual(h.run(env).env, {})
})

test('our own folders stay as they are set', () => {
  const h = home()
  const env = { ORCA_USER_DATA_PATH: h.at('.config/ikarus-desktop'), ORCA_USER_DATA: h.at('.ikarus/below') }
  assert.deepEqual(h.run(env).env, env)
})

test('a folder that the user chose for us wins over one handed down, also in the programs started from there', () => {
  const h = home()
  const chosen = { IKARUS_USER_DATA_PATH: h.at('elsewhere'), ORCA_USER_DATA_PATH: h.at('elsewhere') }
  assert.deepEqual(h.run({ IKARUS_USER_DATA_PATH: h.at('elsewhere'), ORCA_USER_DATA_PATH: h.at('.config/orca') }).env, chosen)
  assert.deepEqual(h.run(chosen).env, chosen)
  assert.deepEqual(h.run({ ORCA_USER_DATA_PATH: h.at('theirs') }, [`--user-data-dir=${h.at('elsewhere')}`]).env, chosen)
  assert.equal(h.run({ IKARUS_USER_DATA_PATH: h.at('.config/orca') }).refused, true)
  const server = { ...chosen, ORCA_USER_DATA: h.at('elsewhere') }
  assert.deepEqual(h.run(server).env, server, 'the command hands the chosen folder to its server by this name')
  assert.deepEqual(h.run({ ...chosen, ORCA_USER_DATA: h.at('theirs') }).env, chosen)
})

test('a link below a folder that the start names is refused', () => {
  const h = home()
  fs.symlinkSync(h.at('.orca'), h.at('elsewhere/link'))
  assert.equal(h.run({ IKARUS_USER_DATA_PATH: h.at('elsewhere') }).refused, true)
  assert.equal(h.run({}, [`--user-data-dir=${h.at('elsewhere')}`]).refused, true)
})

test('a start that names a folder of Orca is refused', () => {
  const h = home()
  assert.equal(h.run({}, [`--user-data-dir=${h.at('.config/orca')}`]).refused, true)
  assert.equal(h.run({}, ['--user-data-dir', h.at('.config/orca')]).refused, true)
})

test('moved base folders of the system count', () => {
  const h = home()
  fs.mkdirSync(h.at('cfg/orca'), { recursive: true })
  fs.mkdirSync(h.at('cfg/ikarus-desktop'), { recursive: true })
  fs.symlinkSync(h.at('cfg/orca'), h.at('cfg/ikarus-desktop/x'))
  assert.equal(h.run({ XDG_CONFIG_HOME: h.at('cfg') }).refused, true)
})

test('the quick look reads each place once, however much is below, and the full one finds the link at the bottom', () => {
  const h = home()
  for (let one = 0; one < 16; one += 1) {
    for (let two = 0; two < 1000; two += 1) fs.mkdirSync(h.at('.config/ikarus-desktop/profiles', `${one}`, `${two}`), { recursive: true })
  }
  fs.symlinkSync(h.at('.orca'), h.at('.config/ikarus-desktop/profiles/15/999/link'))
  const read = []
  const counted = { ...fs, readdirSync: (folder, how) => (read.push(folder), fs.readdirSync(folder, how)) }
  // The best of three counts, each in the time of the processor, because a busy computer makes every clock on the wall too slow.
  let took = Infinity
  for (let one = 0; one < 3; one += 1) {
    read.length = 0
    const start = process.cpuUsage()
    assert.equal(h.run({}, [], { fs: counted, quick: true }).refused, false)
    const { user, system } = process.cpuUsage(start)
    took = Math.min(took, (user + system) / 1000)
  }
  assert.ok(read.length <= 6, `${read.length} folders were read`)
  assert.equal(new Set(read).size, read.length)
  assert.ok(took < 50, `${took} ms`)
  read.length = 0
  assert.equal(h.run({}, [], { fs: counted }).refused, true)
  assert.ok(read.length > 1)
})

test('the quick look refuses a place, its parent and an entry directly in it', () => {
  const inside = home()
  fs.symlinkSync(inside.at('.orca'), inside.at('.ikarus/bots'))
  assert.equal(inside.run({}, [], { quick: true }).refused, true)
  const itself = home()
  fs.rmdirSync(itself.at('.ikarus'))
  fs.symlinkSync(itself.at('.orca'), itself.at('.ikarus'))
  assert.equal(itself.run({}, [], { quick: true }).refused, true)
  const parent = home()
  fs.symlinkSync(parent.at('.config/orca'), parent.at('data'))
  assert.equal(parent.run({ IKARUS_USER_DATA_PATH: parent.at('data/profiles') }, [], { quick: true }).refused, true)
})

test('only the calls that write below our folders take the full look', () => {
  for (const words of [['status'], ['worktree', 'list'], ['terminal', 'send', '--text', 'x'], []]) assert.equal(looksQuickly(words), true, words.join(' '))
  for (const words of [['serve'], ['--json', 'serve', '--port', '1'], ['serve', 'service', 'install'], ['agent', 'hooks', 'off'], ['profile', 'state', 'rollback']]) {
    assert.equal(looksQuickly(words), false, words.join(' '))
  }
})

// Each link that the app makes below its folders, and where the entry of the user may be a link into Orca.
const made = {
  'skill of a Claude profile': ['claude-profiles/1/home/skills/one', '.claude/skills/one'],
  'skills of a Codex home': ['codex-accounts/1/home/skills', '.codex/skills'],
  'rules of a Codex home': ['codex-accounts/1/home/rules', '.codex/rules'],
  'AGENTS.md of a Codex home': ['codex-accounts/1/home/AGENTS.md', '.codex/AGENTS.md'],
  'skills of an Antigravity home': ['antigravity/1/skills', '.gemini/config/skills'],
  'plugin in an OpenCode folder': ['opencode-config-overlays/1/plugins/one.js', '.config/opencode/plugins/one.js'],
  'extension in a Pi folder': ['pi-agent-overlays/1/extensions', '.pi/agent/extensions'],
  'skill of a bot': ['bots/1/skills/one', '.agents/skills/one']
}
for (const [name, [ours, theirs]] of Object.entries(made)) {
  test(`no lock-out by a link of the app: ${name}`, () => {
    const h = home()
    const from = h.at('.config/ikarus-desktop', ours)
    for (const file of [from, h.at(theirs)]) fs.mkdirSync(path.dirname(file), { recursive: true })
    fs.symlinkSync(h.at(theirs), from)
    assert.equal(h.run().refused, false, 'not there yet')
    fs.symlinkSync(h.at('.config/orca/profiles'), h.at(theirs))
    assert.deepEqual(h.run().said, [])
    fs.unlinkSync(from)
    fs.symlinkSync(h.at('.config/orca/profiles'), from)
    assert.equal(h.run().refused, true, 'the same link straight into Orca')
  })
}

for (const theirs of ['.claude/history.jsonl', '.codex/sessions', '.gemini/settings.json', '.config/opencode/opencode.json']) {
  test(`what an agent writes is refused when it ends in Orca, and the sentence names the link to remove: ${theirs}`, () => {
    const h = home()
    fs.mkdirSync(path.dirname(h.at(theirs)), { recursive: true })
    fs.symlinkSync(h.at(theirs), h.at('.config/ikarus-desktop/a/b/link'))
    assert.equal(h.run().refused, false)
    fs.symlinkSync(h.at('.orca/theirs'), h.at(theirs))
    const { said } = h.run()
    assert.equal(said.length, 1)
    assert.ok(said[0].includes(`because ${h.at(theirs)} leads into`), said[0])
    fs.unlinkSync(h.at(theirs))
    assert.equal(h.run().refused, false, 'the link of the app may stay')
  })
}

// The name of a settings folder says nothing. Only what lies in it can be something that an agent just reads.
for (const [ours, theirs, passes] of [
  ['a/link', '.pi/agent/extensions', true],
  ['a/link', '.config/opencode/agent/x', true],
  ['a/link', '.omp/agent/skills/one', true],
  ['a/link', '.claude/agents/one.md', true],
  ['a/link', '.pi/agent/sessions', false],
  ['a/link', '.pi/agent/auth.json', false],
  ['a/link', '.pi/agent/settings.json', false],
  ['a/link', '.omp/agent/sessions', false],
  ['a/link', '.omp/profiles/one/agent/sessions', false],
  ['a/link', '.prime/agent/sessions', false],
  ['a/link', '.config/agents/auth.json', false],
  ['overlays/1/skills/one', 'elsewhere/agent/skills/one', true],
  ['overlays/1/agent/one.md', 'elsewhere/opencode/agent/one.md', true],
  ['overlays/1/sessions', 'elsewhere/agent/sessions', false],
  ['codex/1/sessions', 'elsewhere/plugins/codex/sessions', false]
]) {
  test(`${passes ? 'only read, so it may end in Orca' : 'written by an agent, so it may not end in Orca'}: ${theirs}`, () => {
    const h = home()
    const from = h.at('.config/ikarus-desktop', ours)
    for (const file of [from, h.at(theirs)]) fs.mkdirSync(path.dirname(file), { recursive: true })
    fs.symlinkSync(h.at(theirs), from)
    fs.symlinkSync(h.at('.orca/theirs'), h.at(theirs))
    assert.equal(h.run().refused, !passes)
  })
}

test('folders of agents that a terminal of Orca hands down are dropped, those of the user stay', () => {
  const h = home()
  const kept = { CLAUDE_CONFIG_DIR: h.at('.claude-work'), PATH: h.at('.config/orca/bin'), ZDOTDIR: h.at('.config/orca/zsh') }
  const env = {
    ...kept,
    ORCA_USER_DATA_PATH: h.at('elsewhere'),
    CODEX_HOME: h.at('elsewhere/codex-accounts/1/home'),
    ORCA_CODEX_HOME: h.at('elsewhere/codex-accounts/1/home'),
    OPENCODE_CONFIG_DIR: h.at('.config/orca/opencode-config-overlays/1')
  }
  assert.deepEqual(h.run(env).env, kept)
  const ours = { CODEX_HOME: h.at('.config/ikarus-desktop/codex-accounts/1/home') }
  assert.deepEqual(h.run(ours).env, ours)
})

test('the folder that is checked is the one that is used, also below an account of a terminal', () => {
  for (const [app, kept] of [['elsewhere', {}], ['.config/orca', {}], ['.config/ikarus-desktop', { ORCA_USER_DATA_PATH: '.config/ikarus-desktop' }]]) {
    const h = home()
    const below = h.at(`${app}/data-accounts/1`)
    fs.mkdirSync(`${below}/config/ikarus-desktop`, { recursive: true })
    const handed = { ORCA_USER_DATA_PATH: h.at(app), XDG_CONFIG_HOME: `${below}/config`, XDG_DATA_HOME: `${below}/data`, XDG_STATE_HOME: `${below}/state` }
    const first = h.run(handed)
    assert.equal(first.refused, false, app)
    assert.deepEqual(first.env, Object.fromEntries(Object.entries(kept).map(([name, folder]) => [name, h.at(folder)])), app)
    // The same folder under another name, and the folder of the app under another name.
    fs.symlinkSync(`${below}/config`, h.at('alias'))
    fs.symlinkSync(h.at(app), h.at('app-alias'))
    assert.equal(h.run({ ...handed, XDG_CONFIG_HOME: h.at('alias') }).env.XDG_CONFIG_HOME, undefined, `${app}: a link into it`)
    const turned = h.run({ ORCA_USER_DATA_PATH: h.at('app-alias'), XDG_CONFIG_HOME: `${below}/config` })
    assert.equal(turned.env.XDG_CONFIG_HOME, undefined, `${app}: a link to the app`)
    fs.symlinkSync(h.at('.orca'), h.at('.config/ikarus-desktop/link'))
    assert.equal(h.run(handed).refused, true, `${app}: our usual folder is looked at`)
  }
  const h = home()
  const own = { XDG_CONFIG_HOME: h.at('settings'), XDG_DATA_HOME: h.at('data') }
  assert.deepEqual(h.run(own).env, own, 'a folder of the user stays')
})

test('the check can stand alone in front of a program', () => {
  const h = home()
  fs.symlinkSync(h.at('.orca'), h.at('.ikarus/bots'))
  const alone = new Function(`return (${refuseForeignFolders.toString()})`)()
  const said = []
  const proc = { env: {}, argv: [], platform: 'linux' }
  assert.equal(alone(brand, { fs, path, homedir: () => h.root, proc, say: (text) => said.push(text) }), true)
})
