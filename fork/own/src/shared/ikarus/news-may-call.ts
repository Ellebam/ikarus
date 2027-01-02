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

export const newsMayCall = (method: string): boolean => MAY_CALL.has(method)
