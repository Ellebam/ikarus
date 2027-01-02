// Holds the states of the agents from the events of the app against the watch of today. It changes no agent and no worker.
import type { AgentStatusIpcPayload } from '#shared/agent-status/contracts/agent-status-ipc-payload'
import { splitWorktreeIdForFilesystem } from '#shared/worktree/id'

export type AppRow = Pick<AgentStatusIpcPayload, 'state' | 'agentType' | 'workingMode' | 'worktreeId' | 'connectionId' | 'receivedAt' | 'evidenceObservedAt' | 'providerSessionOnly' | 'agentEnded'>
/** What the comparison reads of one row of `ikarus worker status --json`. */
export type WatchRow = { workspace?: unknown; tool?: unknown; live?: unknown; state?: unknown; wait?: unknown; progressMinutes?: unknown; runningCommand?: unknown }

/** Two agents of one program in one folder stand together as `done works`. */
export type Difference = { tool: string; folder: string; app: string; watch: string }
export type Comparison = {
  at: number
  /** How many folders with an agent of each program were compared. */
  compared: Record<string, number>
  /** Left out, because the agent changed its state while the watch was looking. */
  moved: number
  differences: Difference[]
}

const MINUTE = 60_000
/** From here on the watch of today calls a worker stuck, see STALL in crates/slop-session/src/worker/progress.rs. */
const QUIET_MINUTES = 15
const MISSING = 'missing'
/** The watch still has a row, but the program behind it ended. For the app such an agent is done, or no longer there. */
const GONE = 'gone'

type Words = Map<string, string>

function wordsOf(rows: [folder: string, tool: string, word: string][]): Words {
  const all = new Map<string, string[]>()
  for (const [folder, tool, word] of rows) {
    const key = `${tool}\n${folder}`
    all.set(key, [...(all.get(key) ?? []), word])
  }
  return new Map([...all].map(([key, words]) => [key, words.sort().join(' ')]))
}

function appWord(row: AppRow, now: number): string {
  if (row.state === 'done') return 'done'
  if (row.state !== 'working') return 'waits'
  const quiet = now - (row.evidenceObservedAt ?? row.receivedAt) >= QUIET_MINUTES * MINUTE
  return quiet && row.workingMode !== 'monitoring' ? 'quiet' : 'works'
}

/** The agents of this computer, as the app heard them. */
export function appWords(rows: readonly AppRow[], now: number): Words {
  return wordsOf(
    rows.flatMap((row) => {
      const folder = row.worktreeId && splitWorktreeIdForFilesystem(row.worktreeId)?.worktreePath
      if (!folder || row.connectionId !== null || row.providerSessionOnly || row.agentEnded) return []
      return [[folder, row.agentType === 'antigravity' ? 'agy' : (row.agentType ?? ''), appWord(row, now)]]
    })
  )
}

function watchWord({ live, state, wait, progressMinutes, runningCommand }: WatchRow): string {
  if (live !== true) return GONE
  // `unknown` says only that the watch could not look at the screen.
  if (typeof wait === 'string' && wait !== 'unknown') return 'waits'
  if (state === 'done') return 'done'
  if (state === 'waiting' || state === 'blocked') return 'waits'
  if (state !== 'working') return 'unknown'
  const runs = typeof runningCommand === 'object' && runningCommand !== null
  return typeof progressMinutes === 'number' && progressMinutes >= QUIET_MINUTES && !runs ? 'quiet' : 'works'
}

export function watchWords(rows: readonly WatchRow[]): Words {
  return wordsOf(rows.flatMap((row) => (typeof row.workspace === 'string' ? [[row.workspace, String(row.tool ?? ''), watchWord(row)]] : [])))
}

/** `before` and `after` are the words of the app around the look of the watch, so a change in between is no difference. */
export function compareWorkers(before: Words, watch: Words, after: Words, at: number): Comparison {
  const result: Comparison = { at, compared: {}, moved: 0, differences: [] }
  for (const key of new Set([...before.keys(), ...watch.keys(), ...after.keys()])) {
    const app = after.get(key) ?? MISSING
    if ((before.get(key) ?? MISSING) !== app) {
      result.moved++
      continue
    }
    const watched = watch.get(key) ?? MISSING
    if (app === MISSING && watched.split(' ').every((word) => word === GONE)) continue
    const [tool, folder] = key.split('\n')
    result.compared[tool] = (result.compared[tool] ?? 0) + 1
    const seen = watched.replaceAll(GONE, 'done')
    if (seen !== app) result.differences.push({ tool, folder, app, watch: seen })
  }
  return result
}
