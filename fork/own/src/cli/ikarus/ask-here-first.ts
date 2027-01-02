// A command for another computer goes straight to it, and only this computer knows who started the chat that runs it.
// So a chat asks here first whether it may send such a command at all.
import { readInjectedAgentSessionId } from '#shared/agent-session/lifecycle/launch/agent-session-caller-env'
import { newsMayCall } from '#shared/ikarus/news-may-call'

/** Changes nothing and is not on the list, so a chat of news is refused here. */
const QUESTION = 'host.platform'

export async function askHereFirst(
  method: string,
  remote: boolean,
  here: () => { call: (method: typeof QUESTION) => Promise<unknown> }
): Promise<void> {
  if (remote && readInjectedAgentSessionId() && !newsMayCall(method)) {
    await here().call(QUESTION)
  }
}
