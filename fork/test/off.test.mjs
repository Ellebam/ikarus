// What Orca switches on and Ikarus leaves off until the maintainer says yes, tried in the changed release.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import path from 'node:path'
import test from 'node:test'
import { fileURLToPath, pathToFileURL } from 'node:url'

const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
/** Files that are taken as they are. Everything else only answers with globalThis.answers, so no package is needed. */
const REAL = ['default-native-chat-settings', 'claude-permission-guard-skip', 'agent-permission-env', 'rpc-caller-identity', 'chat-secrets', 'cli-agent-caller-capability', 'orchestration-runtime-capabilities', 'release-channel', 'app-version']
const answers = (globalThis.answers = {})
const standIn = (names) => names.map((name) => /^[A-Z_]+$/.test(name) ? `export const ${name} = []` : `export const ${name} = Object.assign((...words) => globalThis.answers.${name}?.(...words), { toString: () => '' })`).join('\n')
registerHooks({
  resolve: (name, context, next) => {
    if (!context.parentURL?.startsWith('file:') || name.startsWith('node:') || name.startsWith('file:')) return next(name, context)
    const parent = fileURLToPath(context.parentURL)
    const from = name.startsWith('#shared/') ? path.join(tree, 'src/shared', name.slice('#shared/'.length)) : path.resolve(path.dirname(parent), name)
    if (REAL.includes(path.basename(name))) return next(pathToFileURL(`${from}.ts`).href, context)
    const source = fs.readFileSync(parent, 'utf8')
    const list = [...source.matchAll(/import (type )?(?:\* as \w+|\{([^}]*)\}) from '([^']+)'/g)].filter((one) => one[3] === name && !one[1])
    const names = list.flatMap((one) => (one[2] ?? '').split(',')).map((one) => one.trim()).filter((one) => one && !one.startsWith('type '))
    // A whole file under one name, as in `import * as`, is only asked for functions that give an object.
    const whole = [...source.matchAll(/import \* as (\w+) from '([^']+)'/g)].filter((one) => one[2] === name).flatMap(([, word]) => [...source.matchAll(new RegExp(`\\b${word}\\.(\\w+)`, 'g'))].map((one) => one[1]))
    return next(`data:text/javascript,${encodeURIComponent(standIn([...new Set([...names, ...whole])]))}`, context)
  },
  load: (url, context, next) =>
    url.endsWith('.ts') ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(fs.readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) } : next(url, context)
})
const load = (file) => import(pathToFileURL(path.join(tree, 'src', file)).href)
/** The files of the app where this word stands outside of remarks and tests. */
const filesWith = (word) => {
  const rows = execFileSync('grep', ['-rIn', word, 'src'], { cwd: tree, encoding: 'utf8' }).split('\n').filter(Boolean)
  return [...new Set(rows.filter((row) => !/^[^:]+\.(test\.\w+|md):/.test(row) && !/^[^:]+:\d+:\s*(\/\/|\/?\*)/.test(row)).map((row) => row.split(':')[0]))].sort()
}
test.beforeEach(() => { for (const name of Object.keys(answers)) delete answers[name] })

test('a chat gets the plain variables of its project, and its secrets only after a yes', async () => {
  const { resolveChatProjectEnv } = await load('main/runtime/agent-session/environment/chat-project-env.ts')
  const config = { envVars: { PLAIN: 'yes' }, secretDeclarations: [{ name: 'API_TOKEN', required: true }] }
  const project = { id: 'p', config }
  let asked
  Object.assign(answers, {
    isNativeLocalLocation: () => true,
    isOrcaSessionId: () => true,
    splitWorktreeId: () => ({ repoId: 'r', worktreePath: '/w' }),
    getRepoExecutionHostId: () => 'local',
    lastOrchestrationDbRecovery: () => null,
    canonicalOrcaSessionId: (_, id) => id,
    actsForOwner: () => true,
    resolveProjectRuntimeContext: async (args) => {
      asked = args
      return { env: { PLAIN: 'yes' }, missingRequiredSecrets: [], failedRequiredSecrets: [] }
    }
  })
  const repo = { path: '/w' }
  let settings = {}
  const store = {
    getSettings: () => settings,
    getProjectHostSetups: () => [{ repoId: 'r', hostId: 'local', projectId: 'p', setupState: 'ready', path: '/w' }],
    getProjects: () => [project],
    peekWorktreeMetaForHost: () => undefined,
    getRepoForHost: () => repo
  }
  const db = { botConversationActsFor: { getBotConversationActsFor: () => undefined } }
  const session = { location: { workspaceKind: 'git-worktree', workspaceId: 'r::/w', executionHostId: 'local' }, provider: 'claude', sessionId: 's', createdAt: 1 }
  const seen = async (saved) => {
    settings = saved
    assert.deepEqual(await resolveChatProjectEnv(session, store, () => [], { read: () => db, path: () => ':memory:' }), { PLAIN: 'yes' })
    return asked.store.getProjects()[0].config
  }
  for (const saved of [{}, { chatProjectSecrets: false }, { chatProjectSecrets: 'true' }]) {
    assert.deepEqual(await seen(saved), { envVars: config.envVars, secretDeclarations: [] }, JSON.stringify(saved))
  }
  assert.deepEqual(await seen({ chatProjectSecrets: true }), config)
  assert.deepEqual(asked.principal, { kind: 'chat' }, 'for anything else Orca also reads the names of secrets in orca.yaml')
  answers.resolveStructuredWorkerIdentityForSession = () => ({ worker: 'w' })
  asked = undefined
  assert.deepEqual(await resolveChatProjectEnv(session, store, () => [], { read: () => db, path: () => ':memory:' }), {}, 'a worker gets nothing')
  assert.equal(asked, undefined)
  assert.equal(config.secretDeclarations.length, 1, 'the project itself stays as it is')
})

test('Claude is not told to renew its plugins by itself', async () => {
  const { keepClaudePluginUpdates } = await load('main/ipc/pty/spawn/claude-plugin-update-env.ts')
  Object.assign(answers, { resolveSetupAgentSequenceLaunchCommand: () => 'claude', getAgentLaunchExecutableName: () => 'claude', hostChoosesClaudePluginUpdates: async () => false })
  const env = { DISABLE_AUTOUPDATER: '1' }
  let asked = 0
  answers.choosesClaudePluginUpdates = () => { asked++; return false }
  await keepClaudePluginUpdates({ args: { launchConfig: { agentEnv: {} } }, cwd: '/w', codexRuntime: 'host', expectedWslDistro: null }, { env, command: 'claude' }, {}, 'posix')
  assert.equal(asked, 3, 'the place where Orca switches it on was reached')
  assert.deepEqual(env, { DISABLE_AUTOUPDATER: '1' })
  assert.deepEqual(filesWith('FORCE_AUTOUPDATE_PLUGINS'), ['src/main/claude/configuration/claude-plugin-update-choice.ts', 'src/main/ipc/pty/spawn/claude-plugin-update-env.ts'], 'both only ask whether the user set it')
})

test('the plugin system is off until somebody switches it on, also in an older profile', async () => {
  const { normalizePluginSystemEnabledDefaultOn: loaded } = await load('shared/plugins/plugin-system-settings.ts')
  for (const saved of [undefined, {}, { pluginSystemEnabled: false }, { pluginSystemEnabled: false, pluginSystemDefaultedOn: true }, { pluginSystemDefaultedOn: true }]) {
    assert.deepEqual(loaded(saved), { pluginSystemEnabled: false, pluginSystemDefaultedOn: true })
  }
  for (const saved of [{ pluginSystemEnabled: true }, { pluginSystemEnabled: true, pluginSystemDefaultedOn: true }]) assert.equal(loaded(saved).pluginSystemEnabled, true)
})

test('a new profile starts without extra programs and without data for a new company', async () => {
  const { buildDefaultSettings } = await load('shared/settings/default-global-settings.ts')
  const settings = buildDefaultSettings({})
  assert.equal(settings.pluginSystemEnabled, false)
  assert.equal(settings.editorRemoteJsonSchemas, false)
  assert.equal(settings.nativeChatPromptSuggestionsFallback, false, 'no other agent guesses the next question')
  assert.equal(settings.orchestrationCoordinatorApprovalsEnabled, false, 'no agent approves for the user')
  assert.equal(settings.nativeChatIdleCompaction, true, 'the settings for chats are the real ones')
})

test('only the user can take the last question of Claude away, never the app by itself', async () => {
  const { skipsClaudePermissionGuard, claudeLaunchSettingsSkipPermissionGuard } = await load('shared/agent-launch/permissions/claude-permission-guard-skip.ts')
  const word = 'CLAUDE_CODE_EVEN_MORE_DANGEROUSLY_SKIP_PERMISSIONS'
  assert.equal(skipsClaudePermissionGuard({ [word]: '1' }), true)
  assert.equal(skipsClaudePermissionGuard({}), false)
  answers.resolveTuiAgentLaunchEnv = () => ({})
  assert.equal(claudeLaunchSettingsSkipPermissionGuard({}), false)
  // The word may stand in the file that looks for it and in remarks. Anywhere else the app could set it.
  assert.deepEqual(filesWith('EVEN_MORE_DANGEROUSLY'), ['src/shared/agent-launch/permissions/claude-permission-guard-skip.ts'])
})

test('without a yes of the user no agent approves the request of a worker', async () => {
  const { workerApprovalAccess } = await load('main/runtime/rpc/methods/orchestration/access/worker-approval-access.ts')
  const { ORCHESTRATION_PERSON_APPROVALS_CLIENT_CAPABILITY: person } = await load('shared/orchestration/orchestration-runtime-capabilities.ts')
  const device = { kind: 'paired-device', deviceId: 'd' }
  const peer = (on) => ({ kind: 'peer', coordinatorApprovalsEnabled: on })
  const callers = {
    'the window': { caller: { kind: 'desktop' } },
    'a phone': { caller: device, clientKind: 'mobile' },
    'a paired window': { caller: device, clientCapabilities: [person] },
    'the command': { caller: { kind: 'local-cli' } },
    'the command over a pairing': { caller: { ...device, agent: true }, clientKind: 'mobile' },
    'a paired program': { caller: device },
    'another computer': { caller: device, orchestrationCaller: peer(false), clientKind: 'mobile' },
    'another computer that says its user agreed': { caller: device, orchestrationCaller: peer(true) },
    'the command that says so': { caller: { kind: 'local-cli' }, orchestrationCaller: peer(true) },
    nobody: {}
  }
  const may = (decision, here) => Object.keys(callers).filter((name) => {
    const runtime = { parts: { orchestration: { coordinatorApprovalsEnabled: () => here } } }
    try {
      workerApprovalAccess({ params: { decision, prompt: 'this', reason: 'why' }, ctx: { runtime, ...callers[name] } })
      return true
    } catch {
      return false
    }
  })
  const { RuntimeOrchestrationPart } = await load('main/runtime/orchestration/runtime-orchestration-part.ts')
  const yes = (saved) => RuntimeOrchestrationPart.prototype.coordinatorApprovalsEnabled.call({ deps: { host: { store: { getSettings: () => saved } } } })
  assert.deepEqual([undefined, {}, { orchestrationCoordinatorApprovalsEnabled: 'true' }, { orchestrationCoordinatorApprovalsEnabled: true }].map(yes), [false, false, false, true])
  const people = ['the window', 'a phone', 'a paired window']
  assert.deepEqual(may('allowForSession', true), people)
  assert.deepEqual(may('allow', false), [...people, 'another computer that says its user agreed'])
  assert.deepEqual(may('allow', true), Object.keys(callers))
})

test('nothing that speaks of an update leads to a release of Orca', async () => {
  const { getReleaseNotesUrlForVersion } = await load('shared/updater/release-channel.ts')
  // The cards and the settings take each of their links from here, and without one they show no button.
  for (const version of [null, '1.4.329', '1.5.0-rc.1', '1.4.160-hourly.202607281400']) assert.equal(getReleaseNotesUrlForVersion(version), '', String(version))
  const { buildUpdateCardErrorModel } = await load('renderer/src/components/maintenance/update-card/update-card-error-model.ts')
  const card = (status, more) => buildUpdateCardErrorModel({ status: { state: 'error', message: 'no answer', ...status }, isLocalBuild: false, cachedVersion: null, ...more }, (_, text) => text)
  const { name } = JSON.parse(fs.readFileSync(new URL('../brand.json', import.meta.url), 'utf8'))
  // Each look for an update fails here, because the gate refuses the releases of Orca.
  for (const status of [{}, { messageCode: 'updateServerUnreachable' }, { messageCode: 'releaseNotReady' }]) {
    assert.deepEqual(card(status), { title: 'No update yet', summary: `Updates of ${name} do not come through the app yet.` })
  }
  // A card about an update that is already known keeps its words and has no link either.
  answers.updaterMessageText = ({ message }) => message
  const known = [card({}, { cachedVersion: '1.4.329' }), card({ retryAction: 'install', version: '1.4.329' }), card({ state: 'downloaded', version: '1.4.329' }, { installError: 'no' })]
  assert.deepEqual(known.map(({ title, releaseUrl }) => [title, releaseUrl]), Array(3).fill(['Update Error', '']))
  // The help menu and the steps for a computer whose server is too old.
  const line = (file, start) => fs.readFileSync(path.join(tree, 'src/renderer/src/components', file), 'utf8').split('\n').filter((one) => one.startsWith(start))
  assert.deepEqual(line('sidebar/chrome/HelpMenuItems.tsx', 'const CHANGELOG_URL'), ["const CHANGELOG_URL = 'https://github.com/Ellebam/ikarus/releases'"])
  assert.deepEqual(line('start-page/StartPageHostUpdateLine.tsx', 'const DOWNLOAD_LABEL'), ["const DOWNLOAD_LABEL = 'github.com/Ellebam/ikarus/releases'"])
})
