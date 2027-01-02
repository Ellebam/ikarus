// Only the app on this computer knows who started the chat that runs a command. Some commands never ask it, and a command
// for another computer goes straight there. So a chat asks here first, and a chat of news is refused.
import { readInjectedAgentSessionId } from '#shared/agent-session/lifecycle/launch/agent-session-caller-env'
import { RuntimeClientError } from '../runtime/connection/types'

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

/** The app is closed, or the chat belongs to another app. Then a command goes on as it always did. */
const NOT_ITS_APP = new Set(['runtime_unavailable', 'runtime_source_mismatch'])

async function askHere(): Promise<void> {
  const { RuntimeClient } = await import('../runtime/client.js')
  await new RuntimeClient(undefined, undefined, null, null).call(QUESTION)
}

export async function askBeforeOtherComputer(remote: boolean): Promise<void> {
  if (remote && readInjectedAgentSessionId()) {
    await askHere()
  }
}

export async function askBeforeCommand(command: string, context: { client: { isRemote: boolean } }): Promise<void> {
  if (!readInjectedAgentSessionId() || (OPEN.has(command) && !context.client.isRemote)) {
    return
  }
  await askHere().catch((error: unknown) => {
    if (!(error instanceof RuntimeClientError && NOT_ITS_APP.has(error.code))) {
      throw error
    }
  })
}
