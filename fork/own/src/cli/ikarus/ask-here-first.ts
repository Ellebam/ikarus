// Some commands never ask the app, and a command for another computer goes straight there. So a chat of news is refused
// here by its mark. Every other chat first asks the app on this computer, which knows who started it.
import { readInjectedAgentSessionId } from '#shared/agent-session/lifecycle/launch/agent-session-caller-env'
import { NEWS_MARK, ONLY_READS } from '#shared/ikarus/news-may-call'
import { readActiveRuntimeRestart } from '../runtime/connection/runtime-restart-wait'
import { RuntimeClientError } from '../runtime/connection/types'
import { getDefaultUserDataPath } from '../runtime/profile/metadata'

/** Changes nothing and is closed to a chat of news. */
const QUESTION = 'host.platform'

/** These only read. `mcp connect` asks the app itself and offers no tools when it is refused. */
const OPEN = new Set([
  'agent-context',
  'automations list',
  'automations runs',
  'automations show',
  'bot item list',
  'bot item show',
  'bot list',
  'mcp connect',
  'project list',
  'repo list',
  'repo show',
  'status',
  'worktree current',
  'worktree list',
  'worktree ps',
  'worktree show'
])

/** The app is closed or slow, or the chat belongs to another app. Then a command goes on as it always did. */
const NO_ANSWER = new Set(['runtime_unavailable', 'runtime_timeout', 'runtime_source_mismatch', 'runtime_source_unverifiable'])
const PATIENCE_MS = 2_000
/** One command can ask another computer many times. It waits for a silent app only once. */
const silentFor = new Set<string>()

async function askHere(): Promise<void> {
  if (process.env[NEWS_MARK]) {
    throw new RuntimeClientError('forbidden', ONLY_READS)
  }
  const chat = readInjectedAgentSessionId()
  // The client would wait for an app that starts again.
  if (!chat || silentFor.has(chat) || (await readActiveRuntimeRestart(getDefaultUserDataPath()))) {
    return
  }
  const { RuntimeClient } = await import('../runtime/client.js')
  await new RuntimeClient(undefined, PATIENCE_MS, null, null).call(QUESTION).catch((error: unknown) => {
    if (!(error instanceof RuntimeClientError && NO_ANSWER.has(error.code))) {
      throw error
    }
    silentFor.add(chat)
  })
}

export async function askBeforeOtherComputer(remote: boolean): Promise<void> {
  if (remote) {
    await askHere()
  }
}

export async function askBeforeCommand(command: string, context: { client: { isRemote: boolean } }): Promise<void> {
  if (!OPEN.has(command) || context.client.isRemote) {
    await askHere()
  }
}
