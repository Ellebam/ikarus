// What the switch "Agent status hooks" may say. Ikarus writes no hook into a file that Orca uses too, so most programs get none.
import { accessSync, constants, existsSync, readFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'
import { getAppEnvironment } from '#shared/app-lifecycle/app-environment'
import type { AgentHookInstallStatus } from '#shared/agent-hook-listener/configuration/agent-hook-types'
import { BRAND } from '#shared/ikarus/brand'
import { HOOK_OF_ORCA } from '#shared/ikarus/hook-of-orca'
import { claudeHookPluginSettled, getClaudeHookPluginDir } from '../claude/hooks/claude-hook-plugin'
import { hasCodexStart } from './codex-start'

type Agent = AgentHookInstallStatus['agent']

// Programs that write their state into the terminal, from the table in orca/src/main/agent-hooks/README.md.
const SAYS_ITSELF = new Set<Agent>(['claude', 'codex', 'grok', 'kimi', 'copilot', 'antigravity', 'pi', 'omp', 'opencode', 'opencode2', 'qwen-code', 'hermes', 'kiro', 'qoder', 'qoder-cn'])
const LEFT = `${BRAND.name} does not change settings that other apps use too`
const reasonFor = (agent: Agent): string =>
  SAYS_ITSELF.has(agent) ? `Shows only what it reports in the terminal itself, because ${LEFT}.` : `Shows no state, because it reports none itself and ${LEFT}.`
const GONE = 'The hook in its settings does nothing, because the script of Orca is gone.'
const FORBIDDEN = 'Shows only what it reports in the terminal itself, because its own settings forbid hooks.'
const THEIRS_WIN = 'Hooks that you give Codex on its command line, or forbid there, win over this one.'

async function ourHook(agent: Agent): Promise<boolean> {
  if (agent === 'codex') return hasCodexStart()
  if (agent !== 'claude') return false
  await claudeHookPluginSettled
  return existsSync(join(getClaudeHookPluginDir(getAppEnvironment().getPath('userData')), 'hooks', 'hooks.json'))
}
function runs(script: string): boolean {
  try {
    accessSync(script, constants.R_OK | constants.X_OK)
    return true
  } catch {
    return false
  }
}
function read(file: string): string {
  try {
    return readFileSync(file, 'utf8')
  } catch {
    return ''
  }
}
/** Codex runs no hook at all when its settings say so, also none from its command line. */
function forbidsHooks(config: string): boolean {
  let table = ''
  return read(config).split('\n').some((line) => {
    table = line.match(/^\s*\[+\s*([^\]]+?)\s*\]/)?.[1] ?? table
    if (table === 'features') return /^\s*(codex_)?hooks\s*=\s*false\b/.test(line)
    return table === '' && /^\s*features\s*(\.\s*|=\s*\{.*\b)(codex_)?hooks\s*=\s*false\b/.test(line)
  })
}
/** The hook of Orca in a settings file: null without one, and whether the script that it names is there. */
function hookOfOrca(settings: string): { works: boolean } | null {
  const scripts = [...read(settings).matchAll(/\.orca[\\/]{1,2}agent-hooks[\\/]{1,2}([\w-]*hook\.\w+)/g)].map(([, script]) => join(homedir(), dirname(HOOK_OF_ORCA), script))
  return scripts.length > 0 ? { works: scripts.some(runs) } : null
}

const isLeft = (status: AgentHookInstallStatus): boolean => status.state === 'not_installed' || status.errorCode === 'EROFS'

/** The status of a program by what really reports: the hook that we hand to Claude at its start, or a hook of Orca whose script is there. */
export async function trueState(status: AgentHookInstallStatus): Promise<AgentHookInstallStatus> {
  // The check of the release calls a hook of Orca partly installed, also when its script is gone.
  if (!isLeft(status) && status.state !== 'partial') return status
  const configPath = status.configPath || (status.agent === 'claude' ? join(homedir(), '.claude', 'settings.json') : '')
  if (status.agent === 'codex' && forbidsHooks(join(dirname(configPath), 'config.toml'))) return { agent: status.agent, state: 'error', configPath, managedHooksPresent: false, detail: FORBIDDEN }
  const orca = hookOfOrca(configPath)
  if (orca?.works && !isLeft(status)) return status
  if (orca?.works || (await ourHook(status.agent))) return { agent: status.agent, state: 'installed', configPath, managedHooksPresent: true, detail: status.agent === 'codex' && !orca?.works ? THEIRS_WIN : null }
  return orca ? { agent: status.agent, state: 'error', configPath, managedHooksPresent: false, detail: GONE } : status
}

/** For the list of the command: a program without a hook says why. */
export function withReason(status: AgentHookInstallStatus): AgentHookInstallStatus {
  return isLeft(status) ? { ...status, state: 'error', detail: reasonFor(status.agent) } : status
}

/** One line of the switch. A plugin that could not be written has no status, and its saved choice would say on. */
export function switchRow(agent: Agent, status: AgentHookInstallStatus | undefined, onDisk: boolean, enabled: boolean): { agent: Agent; present: boolean; reason?: string } {
  // Our hook goes away in the background, so the choice counts. A hook of Orca goes on telling also when this is off.
  const present = onDisk && (enabled || hookOfOrca(status?.configPath ?? '')?.works === true)
  if (present && status?.state === 'installed' && status.detail) return { agent, present, reason: status.detail }
  if (present || (!enabled && (agent === 'claude' || agent === 'codex'))) return { agent, present }
  return { agent, present, reason: status && !isLeft(status) && status.detail ? status.detail : reasonFor(agent) }
}
