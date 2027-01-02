// A chat that news from GitHub started only reads and writes its answer. It stays that way for good, also when the owner
// writes in it. The app itself notes who started a chat when it opens, so nothing more is stored here.
import { isOrcaSessionId } from '#shared/agent-session/identity/orca-session-address'
import { NEWS_MARK, newsMayCall, ONLY_READS } from '#shared/ikarus/news-may-call'
import type { memberTurnRefuses } from '../runtime/rpc/methods/bots/access/member-turn'
import { readBotConversationActsFor } from '../bots/access/bot-conversation-acts-for'
import { requireStructuredHost } from '../bots/hosts/bot-structured-host'
import type { SessionEnvResolver } from '../runtime/agent-session/launch/structured-session-env-resolver'
import { canonicalOrcaSessionId } from '../runtime/orchestration/addressing/session-lineage/canonical-orca-session-id'
import { readAgentSessionRecordStore } from '../runtime/orchestration/addressing/session-lineage/structured-session-lineage'
import { orchestrationDbClassLoading } from '../runtime/orchestration/db/orchestration-db-class'
import type { OrcaRuntimeService } from '../runtime/orca-runtime'
import { isAgentRpcCaller, resolveRpcCallerIdentity } from '../runtime/rpc/callers/rpc-caller-identity'

const NOT_SEEN = 'Ikarus cannot see right now what started this chat, so it changes nothing. Try again in a moment.'

/** Whether news started this chat, the one before it was cleared, or the one that it is a copy of. Fails when nobody
 *  can tell. */
export async function startedByNews(runtime: OrcaRuntimeService, chat: string): Promise<boolean> {
  await requireStructuredHost(runtime)
  return recordedAsNews(runtime, chat)
}

async function recordedAsNews(runtime: OrcaRuntimeService, chat: string): Promise<boolean> {
  await orchestrationDbClassLoading()
  const records = readAgentSessionRecordStore()
  const db = runtime.parts.orchestration.getOrchestrationDb()
  if (!records || !db) {
    throw new Error('the chats cannot be read')
  }
  const seen = new Set<string>()
  for (let next: string | undefined = chat; next && !seen.has(next); ) {
    seen.add(next)
    const first: string = isOrcaSessionId(next) ? canonicalOrcaSessionId(next) : next
    if (readBotConversationActsFor(runtime, first, db)?.triggeredBy?.source === 'github') {
      return true
    }
    next = (records.getRecord(next)?.forkedFrom ?? records.getRecord(first)?.forkedFrom)?.sessionId
  }
  return false
}

/** Marks the agent of a chat of news when it starts. When nobody can tell, each command still asks the app. */
export const withNewsMark = <Chats extends { resolveSessionEnv: SessionEnvResolver }>(runtime: OrcaRuntimeService, chats: Chats): Chats => ({
  ...chats,
  resolveSessionEnv: async (record, launch) => {
    const env = await chats.resolveSessionEnv(record, launch)
    const news = await recordedAsNews(runtime, record.sessionId).catch(() => false)
    return news ? { ...env, [NEWS_MARK]: '1' } : env
  }
})

/** What a chat of news says stays in it, so the other chats of its bot do not hear of it by themselves. */
export async function withoutNews<Chat extends { id: string }>(runtime: OrcaRuntimeService, chats: Chat[]): Promise<Chat[]> {
  const news = await Promise.all(chats.map(({ id }) => startedByNews(runtime, id)))
  return chats.filter((_, at) => !news[at])
}

/** The check of the app for teams, with the one for chats of news before it. Gives back why a command is refused. */
export const orNews =
  (memberRefuses: typeof memberTurnRefuses) =>
  (...asked: Parameters<typeof memberTurnRefuses>): Promise<string | boolean> | false => {
    const [runtime, method, params, chat, transport, terminal] = asked
    const { callerSessionId }: { callerSessionId?: unknown } = { ...(params ?? {}) }
    const chats = [chat, terminal?.agentSessionId, callerSessionId].filter((one) => typeof one === 'string' && one !== '')
    if (newsMayCall(method) || chats.length === 0 || !isAgentRpcCaller(resolveRpcCallerIdentity(transport))) {
      return memberRefuses(...asked)
    }
    return Promise.all([...new Set(chats)].map((one) => startedByNews(runtime, String(one)))).then<string | boolean, string>(
      (news) => (news.includes(true) ? ONLY_READS : memberRefuses(...asked)),
      () => NOT_SEEN
    )
  }
