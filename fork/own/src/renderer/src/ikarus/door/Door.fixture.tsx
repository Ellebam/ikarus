import { Suspense } from 'react'
import { defineFixture } from '@/component-fixtures/component-fixture'
import { fixtureCos } from '@/component-fixtures/fixture-bot-panel'
import { stubBots } from '@/component-fixtures/fixture-bots'
import { refreshAccessRequests } from '@/lib/bot-access-requests'
import { publishBots } from '@/lib/bot-catalog-snapshot'
import { acceptedAgentStatuses } from '@/store/slices/agent-status/status-ownership/accepted-agent-statuses'
import { makeWorktree } from '@/store/slices/worktrees/worktree.test-fixture'
import { useAppStoreKey } from '@/store/use-app-store-keys'
import type { AppState } from '@/store/types'
import type { AgentStatusEntry } from '#shared/agent-status/contracts/agent-status-types'
import { NeedsYouButton } from './NeedsYouButton'
import { OurPage } from './OurPage'

function App() {
  const view = useAppStoreKey('activeView')
  return (
    <div className="flex h-[calc(100dvh-2rem)] w-[calc(100vw-2rem)] flex-col">
      <div className="w-60 shrink-0"><NeedsYouButton active={view === 'ikarus'} /></div>
      <div className="min-h-0 flex-1">{view === 'ikarus' ? <Suspense><OurPage /></Suspense> : <p>The page before</p>}</div>
    </div>
  )
}
// The states of agents outlive a reset of the store, so an example without agents says so.
const store: Partial<AppState> = { persistedUIReady: true, agentStatusByPaneKey: acceptedAgentStatuses([]) }
/** The button and the page behind it, with the board and the links that a test hands in as window.ikarus. */
export const app = defineFixture({ store, setup: () => stubBots([]), render: () => <App /> })

const MINUTE = 60_000
const start = Date.now()
const WORKTREE = 'garden::/garden/paths'
const leaf = (place: number): string => `${String(place).repeat(8)}-1111-4111-8111-111111111111`
// Each agent of the invented project, and after how many minutes of waiting.
const AGENTS: [title: string, minutes: number, entry: Partial<AgentStatusEntry>][] = [
  ['Plant the beans', 9, { state: 'waiting' }],
  ['Water the herbs', 7, { state: 'blocked', orchestration: { taskId: 'task', dispatchId: 'dispatch', parentPaneKey: `tab-1:${leaf(1)}` } }],
  ['Count the seeds', 5, { state: 'working' }],
  ['Sweep the shed', 4, { state: 'done' }],
  ['Repair the fence', 3, { state: 'done', mainAgent: { state: 'done', outcome: 'failure', stateStartedAt: start - 3 * MINUTE } }]
]
const entries = AGENTS.map(([prompt, minutes, entry], index): AgentStatusEntry => ({
  paneKey: `tab-${index + 1}:${leaf(index + 1)}`,
  worktreeId: WORKTREE,
  agentType: 'claude',
  state: 'working',
  prompt,
  updatedAt: start,
  stateStartedAt: start - minutes * MINUTE,
  stateHistory: [],
  ...entry
}))
const bot = { ...fixtureCos, id: 'bot-garden', name: 'Garden bot', folderWorkspaceId: 'fw-garden' }
const item = { uid: 'item-1', number: 35, title: 'Order new pots', status: 'needs_you', owner: { botId: bot.id, name: bot.name }, lastActivityAt: start - 6 * MINUTE, question: { eventId: 'e1', text: 'Which size?', gist: 'Which size?' } }
const request = { requestId: 'request-1', botId: bot.id, source: 'slack', requester: { name: 'Robin', handle: 'robin' }, createdAt: start - 8 * MINUTE, expiresAt: start + 600 * MINUTE }

/** Agents, a worker of an agent, a bot and a person wait, and one computer is silent. */
export const waiting = defineFixture({
  store: {
    ...store,
    repos: [{ id: 'garden', path: '/garden', displayName: 'garden', badgeColor: '#22c55e', addedAt: 1 }],
    worktreesByRepo: { garden: [makeWorktree({ id: WORKTREE, repoId: 'garden', path: '/garden/paths', displayName: 'paths' })] },
    tabsByWorktree: { [WORKTREE]: entries.map(({ paneKey, prompt }, index) => ({ id: paneKey.split(':')[0], ptyId: `pty-${index}`, worktreeId: WORKTREE, title: prompt, customTitle: prompt, color: null, sortOrder: index, createdAt: start })) },
    agentStatusByPaneKey: acceptedAgentStatuses(entries.map((entry) => [entry.paneKey, entry])),
    sshTargetLabels: new Map([['shed', 'Shed computer']])
  },
  setup: () => {
    stubBots([bot], undefined, { results: { 'bots.items.owner.list': { items: [item], counts: {}, seenEventId: 'e0' }, 'bots.access.list': { ok: true, value: [request] } } })
    publishBots([bot], { threadReplies: false, webhooks: undefined, needsYou: { [bot.id]: 1 } })
    void refreshAccessRequests()
  },
  render: () => <App />
})
