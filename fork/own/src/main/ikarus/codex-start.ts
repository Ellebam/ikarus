// Codex gets our hook on its command line, for one start and trusted only by its own hash. Nothing is saved in a folder of Codex.
import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, readFileSync, renameSync, unlinkSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { isTuiAgentEnabled } from '#shared/agent-launch/catalog/tui-agent-selection'
import { getAppEnvironment } from '#shared/app-lifecycle/app-environment'
import { CODEX_START } from '#shared/ikarus/codex-start'
import { quotePosixShell } from '#shared/shell/launch/shell-argument-quoting'
import { buildCodexManagedHook, CODEX_EVENT_LABEL, CODEX_EVENTS } from '../codex/hooks/definitions/codex-hook-definition'
import { getManagedScript } from '../codex/hooks/definitions/codex-hook-script'
import { computeCodexTrustedHash, computeCodexTrustKey } from '../codex/trust/identity/codex-trust-identity'

// Codex gives this name to all that comes by -c.
const COMMAND_LINE = '/<session-flags>/config.toml'

const ownFolder = (): string => getAppEnvironment().getPath('userData')
const startFile = (userData: string): string => join(userData, 'codex-start', 'arguments')

/**
 * Codex trusts only the words of a hook and not the script that they name. So the words hold the checksum of the script.
 * They read it once, check it and run what they read.
 */
function hookCommand(script: string, sum: string): string {
  const check = 'if command -v sha256sum >/dev/null; then sha256sum; else shasum -a 256; fi'
  return `t=$(cat ${quotePosixShell(script)} && echo x) && h=$(printf %s "\${t%x}" | { ${check}; }) && [ "\${h%% *}" = ${sum} ] && /bin/sh -c "\${t%x}" || cat >/dev/null`
}

function put(file: string, text: string): void {
  if (existsSync(file) && readFileSync(file, 'utf8') === text) return
  mkdirSync(dirname(file), { recursive: true, mode: 0o700 })
  const fresh = `${file}.${process.pid}`
  writeFileSync(fresh, text, { mode: 0o600 })
  renameSync(fresh, file)
}

/** Without the file a Codex tells only what it reports itself, and the switch says so. */
export function publishCodexStart(userData: string = ownFolder()): void {
  if (process.platform === 'win32') return
  try {
    write(userData)
  } catch (error) {
    console.warn('[agent-hooks] the start of Codex could not be written', error)
  }
}

/** The script stands under its checksum, so a Codex that runs keeps its own one when Ikarus brings a new one. */
function write(userData: string): void {
  const text = getManagedScript('posix')
  const sum = createHash('sha256').update(text).digest('hex')
  const script = join(dirname(startFile(userData)), `${sum}.sh`)
  const command = hookCommand(script, sum)
  const trust: string[] = []
  const hooks = CODEX_EVENTS.map((event) => {
    const { timeout } = buildCodexManagedHook(command, event)
    const place = { sourcePath: COMMAND_LINE, eventLabel: CODEX_EVENT_LABEL[event], groupIndex: 0, handlerIndex: 0 }
    trust.push(`${JSON.stringify(computeCodexTrustKey(place))}={trusted_hash="${computeCodexTrustedHash({ ...place, command, timeoutSec: timeout })}"}`)
    return `hooks.${event}=[{hooks=[{type="command",command=${JSON.stringify(command)},timeout=${timeout}}]}]`
  })
  put(script, text)
  put(startFile(userData), `${[...hooks, `hooks.state={${trust.join(',')}}`].join('\n')}\n`)
}

/** Off counts at once, also in a terminal that is open. */
export function removeCodexStart(): void {
  if (hasCodexStart()) unlinkSync(startFile(ownFolder()))
}

export function hasCodexStart(): boolean {
  return existsSync(startFile(ownFolder()))
}

type Terminal = { userDataPath: string; isWsl?: boolean; agentStatusHooksEnabled?: boolean; allowLocalHook?: (agent: 'codex') => boolean; disabledTuiAgents?: Iterable<unknown> | null }

/** A terminal knows the place of the file also while it is not there, so switching on later reaches it. */
export function applyCodexStartEnv(env: Record<string, string>, opts: Terminal): void {
  delete env[CODEX_START]
  if (process.platform === 'win32' || opts.isWsl || !isTuiAgentEnabled('codex', opts.disabledTuiAgents)) return
  env[CODEX_START] = startFile(opts.userDataPath)
  if (opts.agentStatusHooksEnabled && opts.allowLocalHook?.('codex') !== false) publishCodexStart(opts.userDataPath)
}

/** At the start of the app and after the first set-up, so the switch is right before the first terminal. */
export function followCodexSwitch(on: boolean): void {
  if (on) publishCodexStart()
  else removeCodexStart()
}
