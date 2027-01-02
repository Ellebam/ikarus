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
    if (name === '#shared/app-lifecycle/app-environment') return next('data:text/javascript,export const getAppEnvironment=()=>({getPath:()=>globalThis.ownData})', context)
    // The list of agents below Claude is another plugin with half the app behind it.
    if (name.endsWith('/agent-view-service')) return next('data:text/javascript,export const getClaudeAgentViewService=()=>({read:()=>null})', context)
    if (name.endsWith('/windows-security-addon') || (!/^(\.|#|node:|file:|data:)/.test(name) && !isBuiltin(name))) {
      // A package is installed later, and a helper for Windows is built later. Nothing here needs what they do, so each word of it answers with itself.
      const text = fs.readFileSync(new URL(context.parentURL), 'utf8')
      const words = [...text.matchAll(/(?:import|export) ([^;'"]*?) from '([^']+)'/g)].filter((one) => one[2] === name).flatMap((one) => one[1].match(/\{([^}]*)\}/)?.[1].split(',') ?? []).map((one) => one.trim().split(' as ')[0]).filter((one) => one && !one.startsWith('type '))
      const source = `const it = new Proxy(function () {}, { get: (_, key) => (key === Symbol.toPrimitive ? () => '' : it), apply: () => it, construct: () => it }); export default it; ${[...new Set(words)].map((one) => `export const ${one} = it`).join(';')}`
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
