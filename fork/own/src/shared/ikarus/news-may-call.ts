// What a chat that news from GitHub started may ask of the app. Each of these only reads. Every other command is refused
// there, also one that the app gets later, until somebody puts it on this list.
const MAY_CALL = new Set([
  'automation.list',
  'automation.runs',
  'automation.show',
  'bots.items.list',
  'bots.items.show',
  'bots.list',
  'project.list',
  'repo.list',
  'repo.show',
  'status.get',
  'worktree.list',
  'worktree.ps',
  'worktree.show'
])

export const ONLY_READS = 'News from GitHub started this chat, so it can only read and write its answer here.'

/** The app gives this to the agent of such a chat, so its commands stay refused when the app does not answer. */
export const NEWS_MARK = 'IKARUS_NEWS_CHAT'

export const newsMarkOf = (env: Readonly<Record<string, string | undefined>>): Record<string, string> =>
  env[NEWS_MARK] ? { [NEWS_MARK]: '1' } : {}

export const newsMayCall = (method: string): boolean => MAY_CALL.has(method)
