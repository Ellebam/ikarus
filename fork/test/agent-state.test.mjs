// An agent in a terminal of Ikarus tells its state without a hook in a file that Orca uses too, and the switch says what is true.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import { isBuiltin, registerHooks, stripTypeScriptTypes } from 'node:module'
import os from 'node:os'
import path from 'node:path'
import test from 'node:test'
import { pathToFileURL } from 'node:url'

const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const at = (...steps) => pathToFileURL(path.join(tree, 'src', ...steps)).href
registerHooks({
  resolve: (name, context, next) => {
    if (name === '#shared/app-lifecycle/app-environment') return next('data:text/javascript,export const hasAppEnvironment=()=>true;export const getAppEnvironment=()=>({getPath:()=>globalThis.ownData})', context)
    // The list of agents below Claude is another plugin with half the app behind it.
    if (name.endsWith('/agent-view-service')) return next('data:text/javascript,export const getClaudeAgentViewService=()=>({read:()=>null})', context)
    if (name.endsWith('/windows-security-addon') || (!/^(\.|#|node:|file:|data:)/.test(name) && !isBuiltin(name))) {
      // A package is installed later, and a helper for Windows is built later. Nothing here needs what they do, so each word of it answers with itself.
      const text = fs.readFileSync(new URL(context.parentURL), 'utf8')
      const words = [...text.matchAll(/(?:import|export) ([^;'"]*?) from '([^']+)'/g)].filter((one) => one[2] === name).flatMap((one) => one[1].match(/\{([^}]*)\}/)?.[1].split(',') ?? []).map((one) => one.trim().split(' as ')[0]).filter((one) => one && !one.startsWith('type '))
      for (const [, whole] of text.matchAll(/import \* as (\w+) from/g)) words.push(...[...text.matchAll(new RegExp(`\\b${whole}\\s*\\.\\s*(\\w+)`, 'g'))].map((one) => one[1]))
      const source = `const it = new Proxy(function () {}, { get: (_, key) => (key === Symbol.toPrimitive ? () => '' : it), apply: () => it, construct: () => it }); export default it; ${[...new Set(words)].map((one) => `export { it as ${one} }`).join(';')}`
      return next(`data:text/javascript,${encodeURIComponent(source)}`, context)
    }
    const place = name.startsWith('#shared/') ? at('shared', `${name.slice(8)}.ts`) : name.startsWith('.') && !/\.[cm]?[jt]s$/.test(name) ? new URL(`${name}.ts`, context.parentURL).href : name
    return next(place, context)
  },
  load: (url, context, next) =>
    url.endsWith('.ts') ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(fs.readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) } : next(url, context)
})

const { wrapRuntimeHomeHookCommand } = await import(at('main/agent-hooks/installation/commands/runtime-home-hook-command.ts'))
const { buildPosixClaudeHookPluginGuardLines } = await import(at('main/claude/hooks/claude-hook-plugin-guard.ts'))
const shells = await import(at('shared/shell/launch/agents/claude-shell-function.ts'))
const { applyClaudeHookPluginEnv } = await import(at('main/pty/host-env/claude-agent-view.ts'))
const { publishClaudeHookPlugin, removeClaudeHookPlugin } = await import(at('main/claude/hooks/claude-hook-plugin.ts'))
const { isOwnedManagedHookCommand } = await import(at('main/agent-hooks/installation/commands/managed-hook-command-ownership.ts'))
const { formatAgentToolPreview } = await import(at('shared/agent-status/presentation/agent-row-tool-preview.ts'))

/** A home with the files that a case needs. Orca's hook is written as Orca writes it. */
function person(t, { orcaHook = false, orcaScript = false, plugin = true } = {}) {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), "agent state's-"))
  t.after(() => fs.rmSync(home, { recursive: true, force: true }))
  const put = (place, text, mode = 0o644) => {
    const file = path.join(home, place)
    fs.mkdirSync(path.dirname(file), { recursive: true })
    fs.writeFileSync(file, text, { mode })
    return file
  }
  put('.claude/settings.json', orcaHook ? JSON.stringify({ hooks: { Stop: [{ hooks: [{ type: 'command', command: 'if [ -f "${HOME-}/.orca/agent-hooks/claude-hook.sh" ]; then /bin/sh "${HOME-}/.orca/agent-hooks/claude-hook.sh"; fi' }] }] } }) : '{"theme":"dark"}')
  if (orcaScript) put('.orca/agent-hooks/claude-hook.sh', '#!/bin/sh\n', 0o755)
  const own = path.join(home, '.config/ikarus-desktop')
  const folder = path.join(own, 'claude-hook-plugin/orca-status-hooks')
  if (plugin) put('.config/ikarus-desktop/claude-hook-plugin/orca-status-hooks/hooks/hooks.json', '{"hooks":{}}')
  put('bin/claude', '#!/bin/sh\necho "plugins:${CLAUDE_CODE_PLUGIN_DIRS-}"\n', 0o755)
  return { home, own, folder, put, env: { HOME: home, PATH: `${home}/bin:/usr/bin:/bin`, ORCA_CLAUDE_HOOK_PLUGIN_DIR: folder, ORCA_PANE_KEY: 'one' } }
}

test('the hook of Claude runs the script in the folder of Ikarus', (t) => {
  const { home, put, env } = person(t)
  put('.ikarus/agent-hooks/claude-hook.sh', `#!/bin/sh\ncat > "$HOME/told"\n`, 0o755)
  const command = wrapRuntimeHomeHookCommand('claude-hook', { neutralJsonWhenMissing: true, posixOnly: true })
  const ran = spawnSync('/bin/sh', ['-c', command], { env, input: 'hello' })
  assert.equal(ran.status, 0, String(ran.stderr))
  assert.ok(fs.existsSync(path.join(home, 'told')), `the script of Ikarus did not run: ${command.slice(0, 200)}`)
  assert.equal(fs.readFileSync(path.join(home, 'told'), 'utf8'), 'hello')
})

test('each way to start Claude in a terminal gets our hook once, and plugins of the person stay', (t) => {
  const { home, own, env } = person(t)
  const folder = path.join(own, 'claude-hook-plugin/orca-status-hooks')
  const given = { ...env, CLAUDE_CODE_PLUGIN_DIRS: '/plugins/mine' }
  applyClaudeHookPluginEnv(given, { userDataPath: own })
  const ways = [['/bin/sh', `exec ${JSON.stringify(path.join(home, 'bin/claude'))}`]]
  for (const [shell, text] of [['bash', shells.getPosixClaudeShellFunction()], ['zsh', shells.getPosixClaudeShellFunction()], ['fish', shells.getFishClaudeShellFunction()]]) {
    if (spawnSync(shell, ['-c', 'true']).status === 0) ways.push([shell, `${text}\nclaude`])
  }
  for (const [shell, text] of ways) {
    const ran = spawnSync(shell, ['-c', text], { env: given, encoding: 'utf8' })
    assert.equal(ran.stdout.trim(), `plugins:/plugins/mine:${folder}`, `${shell}: ${ran.stderr}`)
  }
})

const OURS = JSON.stringify({ hooks: { Stop: [{ hooks: [{ type: 'command', command: '/bin/sh "${HOME-}/.ikarus/agent-hooks/claude-hook.sh"' }] }] } })
for (const [name, files, told, change] of [
  ['nobody else has a hook', {}, true],
  ['the hook of Orca works', { orcaHook: true, orcaScript: true }, false],
  ['Orca was removed and its hook still stands in the settings', { orcaHook: true }, true],
  ['the script of Orca cannot run', { orcaHook: true, orcaScript: true }, true, ({ home }) => fs.chmodSync(path.join(home, '.orca/agent-hooks/claude-hook.sh'), 0o644)],
  ['the script of Orca is there without its hook', { orcaScript: true }, true],
  ['the folder of an account has our hook in its settings already', {}, false, ({ put }) => put('.claude/settings.json', OURS)]
]) {
  test(`each event is told once: ${name}`, (t) => {
    const one = person(t, files)
    change?.(one)
    const ran = spawnSync('/bin/sh', ['-c', `${buildPosixClaudeHookPluginGuardLines().join('\n')}\necho told`], { env: { ...one.env, CLAUDE_PLUGIN_ROOT: one.folder }, encoding: 'utf8' })
    assert.equal(ran.stdout.trim(), told ? 'told' : '', ran.stderr)
  })
}

test('our own hook and the one of Orca are known as hooks of the app, one of a person is not', () => {
  const names = new Set(['claude-hook.sh', 'claude-hook.cmd'])
  const ours = wrapRuntimeHomeHookCommand('claude-hook', { neutralJsonWhenMissing: true })
  for (const [command, known] of [[ours, true], [ours.replaceAll('/.ikarus/', '/.orca/'), true], [ours.replaceAll('/.ikarus/', '/.mine/'), false]]) {
    assert.equal(isOwnedManagedHookCommand(command, names, 'claude'), known, command.slice(0, 300))
  }
})

test('a waiting agent shows what it asks, also without a hook, and a working one shows no loose words', () => {
  const entry = { agentType: 'codex', toolInput: 'approve Bash: rm old.txt', observation: { origin: 'osc' } }
  assert.equal(formatAgentToolPreview(entry, 'waiting'), 'approve Bash: rm old.txt')
  assert.equal(formatAgentToolPreview(entry, 'working'), '')
})

/** The state of the switch, as the app reads it in the home of this person. */
async function ours(t, files) {
  const one = person(t, files)
  const before = process.env.HOME
  process.env.HOME = one.home
  globalThis.ownData = one.own
  t.after(() => (process.env.HOME = before))
  const code = await import(at('main/ikarus/agent-state.ts'))
  const { hasAgentHooksOnDisk } = await import(at('shared/agent-hook-listener/configuration/agent-status-hooks-setting.ts'))
  const switchRow = (agent, given, enabled) => code.switchRow(agent, given, given !== undefined && hasAgentHooksOnDisk(given), enabled)
  return { ...one, ...code, switchRow }
}
const status = (home, agent, more = {}) => ({ agent, state: 'not_installed', configPath: path.join(home, '.claude/settings.json'), managedHooksPresent: false, detail: null, ...more })
const refused = { state: 'error', errorCode: 'EROFS', detail: 'EROFS: Ikarus does not change files' }

test('the switch says on for Claude when its state comes, by our hook or by the one of Orca', async (t) => {
  for (const [files, on] of [[{}, true], [{ orcaHook: true, orcaScript: true, plugin: false }, true], [{ orcaHook: true }, true], [{ orcaHook: true, plugin: false }, false], [{ plugin: false }, false]]) {
    const { home, trueState } = await ours(t, files)
    const said = await trueState(status(home, 'claude', refused))
    assert.equal(said.state === 'installed' && said.managedHooksPresent, on, JSON.stringify({ files, said }))
  }
})

test('a status that says more than a refused write stays as it is', async (t) => {
  for (const files of [{ plugin: false }, { plugin: false, orcaHook: true }]) {
    const { home, trueState } = await ours(t, files)
    for (const more of [{ state: 'skipped', skipReason: 'cli_not_found', detail: 'CLI not found' }, { state: 'error', failureKind: 'parse', detail: 'Could not parse' }]) {
      for (const agent of ['claude', 'codex']) assert.deepEqual(await trueState(status(home, agent, more)), status(home, agent, more))
    }
  }
})

test('the switch is off for a program without our hook, with the reason in one sentence', async (t) => {
  const { home, switchRow, withReason } = await ours(t)
  for (const [agent, start] of [['codex', 'Shows only what it reports in the terminal itself'], ['opencode', 'Shows only what it reports in the terminal itself'], ['cursor', 'Shows no state']]) {
    for (const given of [status(home, agent), status(home, agent, refused), undefined]) {
      const row = switchRow(agent, given, true)
      assert.equal(row.present, false, agent)
      assert.ok(row.reason.startsWith(start) && row.reason.match(/\./g).length === 1, row.reason)
    }
    const line = withReason(status(home, agent))
    assert.ok(line.state === 'error' && line.detail.startsWith(start), JSON.stringify(line))
  }
})

test('a hook of Orca in the settings of another program counts only with its script', async (t) => {
  const { home, put, switchRow, trueState } = await ours(t)
  const configPath = put('.codex/hooks.json', '{"command":"/bin/sh \\"${HOME-}/.orca/agent-hooks/codex-hook.sh\\""}')
  // The check of the release looks for our script. Seen in the app: it calls the hook of Orca for Codex and Antigravity partly installed.
  const partial = { state: 'partial', managedHooksPresent: true, detail: "Managed hook differs from Ikarus's for events: Stop" }
  for (const given of [{}, refused, partial].map((more) => status(home, 'codex', { ...more, configPath }))) {
    fs.rmSync(path.join(home, '.orca'), { recursive: true, force: true })
    put('.orca/agent-hooks/claude-hook.sh', '#!/bin/sh\n', 0o755)
    const gone = switchRow('codex', await trueState(given), true)
    assert.deepEqual([gone.present, /script of Orca is gone/.test(gone.reason)], [false, true], gone.reason)
    put('.orca/agent-hooks/codex-hook.sh', '#!/bin/sh\n', 0o755)
    assert.deepEqual(switchRow('codex', await trueState(given), true), { agent: 'codex', present: true })
  }
})

test('Claude switched off is off at once, and off needs no reason', async (t) => {
  const { home, switchRow, trueState } = await ours(t)
  assert.deepEqual(switchRow('claude', await trueState(status(home, 'claude')), false), { agent: 'claude', present: false })
  assert.deepEqual(switchRow('claude', await trueState(status(home, 'claude')), true), { agent: 'claude', present: true })
})

test('the switch waits until our hook is written or gone', async (t) => {
  const { home, trueState } = await ours(t, { plugin: false })
  publishClaudeHookPlugin({ agent: 'claude' }, {}, { install: [], retire: [] }, '', null)
  assert.equal((await trueState(status(home, 'claude'))).state, 'installed')
  removeClaudeHookPlugin('claude')
  assert.equal((await trueState(status(home, 'claude'))).state, 'not_installed')
})

const { applyCodexStartEnv, publishCodexStart, removeCodexStart } = await import(at('main/ikarus/codex-start.ts'))
const codexShells = await import(at('shared/shell/launch/agents/codex-shell-function.ts'))

/** A person whose `codex` prints each argument on its own line, and the shells of this computer with our function for it. */
function codexPerson(t) {
  const one = person(t)
  one.put('bin/codex', '#!/bin/sh\n[ "$1" = --help ] || printf "%s\\n" "$@"\n', 0o755)
  const env = { HOME: one.home, PATH: one.env.PATH }
  applyCodexStartEnv(env, { userDataPath: one.own, agentStatusHooksEnabled: true })
  const start = fs.readFileSync(env.IKARUS_CODEX_START, 'utf8').trimEnd().split('\n')
  const shells = [['bash', codexShells.getPosixCodexShellLaunchPreflight()], ['zsh', codexShells.getPosixCodexShellLaunchPreflight()], ['fish', codexShells.getFishCodexShellLaunchPreflight()]].filter(([shell]) => spawnSync(shell, ['-c', 'true']).status === 0)
  const args = ([shell, text], words, more = {}) => {
    const ran = spawnSync(shell, ['-c', `${text}\ncodex ${words}`], { env: { ...env, ...more }, encoding: 'utf8' })
    assert.equal(ran.stderr, '', shell)
    return ran.stdout.trimEnd().split('\n')
  }
  return { ...one, env, start, shells, args }
}
const withStart = (start, words) => [...start.flatMap((line) => ['-c', line]), ...words]

test('Codex gets our hook at its start in each shell, before the words of the person', (t) => {
  const { start, shells: all, args } = codexPerson(t)
  assert.equal(start.length, 10)
  for (const shell of all) assert.deepEqual(args(shell, `-c "hooks.Stop=[]" exec 'two words'`), withStart(start, ['-c', 'hooks.Stop=[]', 'exec', 'two words']), shell[0])
})

test('Codex gets no hook of ours while the one of Orca tells the same, when hooks are off or when it shares its server', async (t) => {
  const { home, own, put, env, start, shells: all, args } = codexPerson(t)
  for (const shell of all) {
    put('.codex/hooks.json', '{"command":"/bin/sh \\"${HOME-}/.orca/agent-hooks/codex-hook.sh\\""}')
    assert.deepEqual(args(shell, 'exec'), withStart(start, ['exec']), `${shell[0]}: Orca was removed`)
    const script = put('.orca/agent-hooks/codex-hook.sh', '#!/bin/sh\n')
    assert.deepEqual(args(shell, 'exec'), withStart(start, ['exec']), `${shell[0]}: the hook of Orca cannot run its script`)
    fs.chmodSync(script, 0o755)
    assert.deepEqual(args(shell, 'exec'), ['exec'], `${shell[0]}: Orca tells`)
    assert.deepEqual(args(shell, 'exec', { CODEX_HOME: path.join(home, 'other') }), withStart(start, ['exec']), `${shell[0]}: another folder of Codex without the hook of Orca`)
    fs.rmSync(path.join(home, '.codex'), { recursive: true })
    fs.rmSync(path.join(home, '.orca'), { recursive: true })
    assert.deepEqual(args(shell, 'agents'), ['agents'], `${shell[0]}: a shared server`)
  }
  globalThis.ownData = own
  removeCodexStart()
  for (const shell of all) assert.deepEqual(args(shell, 'exec'), ['exec'], `${shell[0]}: off reaches an open terminal`)
  publishCodexStart()
  for (const shell of all) assert.deepEqual(args(shell, 'exec'), withStart(start, ['exec']), `${shell[0]}: on again too`)
  assert.ok(env.IKARUS_CODEX_START.startsWith(own))
})

test('a terminal gets no start of Codex when Codex is switched off or runs in Linux on Windows', (t) => {
  const { own } = person(t)
  for (const more of [{ disabledTuiAgents: ['codex'] }, { isWsl: true }]) {
    const env = { IKARUS_CODEX_START: '/of/another/app' }
    applyCodexStartEnv(env, { userDataPath: own, agentStatusHooksEnabled: true, ...more })
    assert.deepEqual(env, {})
  }
  for (const more of [{ agentStatusHooksEnabled: false }, { agentStatusHooksEnabled: true, allowLocalHook: (agent) => agent !== 'codex' }]) {
    const env = {}
    applyCodexStartEnv(env, { userDataPath: own, ...more })
    assert.equal(fs.existsSync(env.IKARUS_CODEX_START), false, 'hooks are off, for all or for Codex alone')
  }
})

test('the hook of Codex runs only the script that its hash stands for', (t) => {
  const { env, home, start } = codexPerson(t)
  const command = JSON.parse(start.find((line) => line.startsWith('hooks.Stop=')).match(/command=("(?:[^"\\]|\\.)*")/)[1])
  const [script] = fs.readdirSync(path.dirname(env.IKARUS_CODEX_START)).filter((name) => name.endsWith('.sh'))
  const file = path.join(path.dirname(env.IKARUS_CODEX_START), script)
  const run = () => spawnSync('/bin/sh', ['-c', command], { env: { HOME: home, PATH: '/usr/bin:/bin' }, input: '{}', encoding: 'utf8' })
  // The script of the release ends early without a terminal. Words of the shell show whether it ran.
  const traced = spawnSync('/bin/sh', ['-xc', command], { env: { HOME: home, PATH: '/usr/bin:/bin' }, input: '{}', encoding: 'utf8' })
  assert.match(traced.stderr, /\/bin\/sh -c/)
  fs.appendFileSync(file, `touch "$HOME/changed"\n`)
  assert.equal(run().status, 0)
  assert.equal(fs.existsSync(path.join(home, 'changed')), false)
  assert.doesNotMatch(spawnSync('/bin/sh', ['-xc', command], { env: { HOME: home, PATH: '/usr/bin:/bin' }, input: '{}', encoding: 'utf8' }).stderr, /\/bin\/sh -c/)
  fs.unlinkSync(file)
  assert.equal(run().status, 0, 'without its script it says nothing')
})

test('the switch says on for Codex with our start, and off with the reason when its settings forbid hooks', async (t) => {
  const { own, put, switchRow, trueState } = await ours(t)
  const configPath = put('.codex/hooks.json', '{}')
  const row = async () => switchRow('codex', await trueState(status('', 'codex', { ...refused, configPath })), true)
  assert.equal((await row()).present, false)
  publishCodexStart(own)
  for (const [config, on] of [['', true], ['[features]\nhooks = true\n', true], ['[tui]\nhooks = false\n', true], ['[features]\nhooks = false\n', false], ['features.hooks = false\n', false], ['features = { hooks = false }\n', false], ['model = "a"\n[features] # mine\ncodex_hooks=false\n', false]]) {
    put('.codex/config.toml', config)
    const said = await row()
    assert.equal(said.present, on, config)
    assert.match(said.reason, on ? /command line, or forbid there, win/ : /its own settings forbid hooks/, config)
  }
  put('.codex/config.toml', '')
  const partial = await trueState(status('', 'codex', { state: 'partial', managedHooksPresent: true, detail: 'Managed hook differs', configPath: put('.codex/hooks.json', '"~/.orca/agent-hooks/codex-hook.sh"') }))
  assert.match(switchRow('codex', partial, true).reason, /win over this one/, 'Orca was removed and ours tells')
  fs.unlinkSync(path.join(own, 'codex-start', 'arguments'))
  assert.deepEqual(switchRow('codex', await trueState(status('', 'codex', { ...refused, configPath })), false), { agent: 'codex', present: false }, 'off needs no reason')
})

test('a person who keeps chat in the first set-up gets the hooks switched on too', async () => {
  const { startAgentHookBirthProof } = await import(at('main/agent-hooks/installation/agent-hook-birth-proof.ts'))
  for (const agentDefaultSurface of ['terminal', 'chat']) {
    const settings = { agentDefaultSurface }
    const store = {
      profileBornThisLoad: true,
      getSettings: () => settings,
      parts: { preferences: { getOnboarding: () => ({ closedAt: 1 }) } },
      updateSettingsAndFlush: async (patch, { shouldUpdate, onCommitted }) => shouldUpdate(settings) && (Object.assign(settings, patch), onCommitted())
    }
    await startAgentHookBirthProof(store, { rootTrace: 'absent', isServeMode: false, readFootprint: async () => 'absent' })
    assert.deepEqual([settings.agentStatusHooksEnabled, settings.agentHookAdmission], [true, { version: 3, phase: 'awaiting_launch' }], agentDefaultSurface)
  }
})

test('the start of Codex follows the switch when the app starts, before any terminal', async (t) => {
  const { own } = await ours(t)
  const { reconcileStartupManagedAgentHooks } = await import(at('main/agent-hooks/installation/managed-agent-hook-startup.ts'))
  for (const agentStatusHooksEnabled of [true, false]) {
    // Only Codex is chosen, and the release leaves it to a later step of its own.
    const settings = { agentStatusHooksEnabled, agentHookAdmission: { version: 3, phase: 'settled', selectedHookIds: ['codex'] } }
    await reconcileStartupManagedAgentHooks({ getSettings: () => settings, isQuitting: () => false, birthProof: true, shouldHydrateShellPath: false })
    assert.equal(fs.existsSync(path.join(own, 'codex-start', 'arguments')), agentStatusHooksEnabled)
  }
})
