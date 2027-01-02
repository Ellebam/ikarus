import { useMemo, useState, useSyncExternalStore } from 'react'
import { ActivityInboxBotItemsReader, useActivityInboxBotSources } from '@/components/activity/inbox/ActivityInboxBotRows'
import { buildBotItemEntries } from '@/components/activity/inbox/activity-inbox-bot-item-reads'
import { ActivityInboxEntryRow, type ActivityInboxEntry } from '@/components/activity/inbox/activity-inbox-entries'
import { useBotItemsByBot } from '@/components/activity/inbox/use-bot-items-by-bot'
import { useActivityThreadActionBindings } from '@/components/activity/thread-list/use-activity-thread-action-bindings'
import type { AgentPaneThread } from '@/components/activity/threads/activity-thread-types'
import { useSidebarHostScopeOptions } from '@/components/sidebar/worktree-list/controls/use-sidebar-host-scope-options'
import { sidebarHostDisplayLabel } from '@/components/sidebar/worktree-list/controls/sidebar-host-options'
import { readBots, subscribeToBotChanges } from '@/lib/bot-catalog-snapshot'
import { botRefKey } from '@/lib/bot-hosts'
import { useAppStore } from '@/store'
import { useWaitingAgents } from './waiting-agents'

const NO_THREADS: AgentPaneThread[] = []
// A bot's item stays until it is answered, also when it was read or cleared in the inbox of Orca.
const NO_MARKS = {}

/** The computers that the app knows and that do not answer now. What waits there is missing in the list. */
export function SilentComputers() {
  const { hostOptions } = useSidebarHostScopeOptions()
  const silent = hostOptions.filter(({ health }) => health !== 'local' && health !== 'available').map((host) => sidebarHostDisplayLabel(host))
  return silent.length > 0 ? <p role="status" className="text-sm wrap-anywhere">No word from {silent.join(', ')}. What waits there is not in this list.</p> : null
}

/** Agents, bots and people who ask for access, with the rows that Orca has for them. */
export function WaitingRows() {
  const agents = useWaitingAgents()
  const allBots = useSyncExternalStore(subscribeToBotChanges, readBots)
  const sources = useActivityInboxBotSources()
  const [itemsByBot, onItems] = useBotItemsByBot()
  const [open, setOpen] = useState<string | null>(null)
  const entries = useMemo(() => {
    const counted = new Map(sources.bots.map(({ bot }) => [botRefKey(bot), bot]))
    const all: ActivityInboxEntry[] = [...agents, ...buildBotItemEntries(itemsByBot, counted, NO_MARKS, null)]
    for (const request of sources.requests) {
      const bot = allBots.find(({ id, hostId }) => id === request.botId && hostId === request.hostId) ?? null
      all.push({ kind: 'access', key: `access:${request.hostId}:${request.requestId}`, at: request.createdAt, request, bot })
    }
    return all.sort((a, b) => a.at - b.at)
  }, [agents, allBots, sources, itemsByBot])
  const { acknowledgeAgents, unacknowledgeAgents } = useAppStore.getState()
  const { selectThread } = useActivityThreadActionBindings({
    visibleThreads: NO_THREADS,
    markAllReadThreads: NO_THREADS,
    acknowledgeAgents,
    unacknowledgeAgents
  })
  return (
    <>
      {sources.bots.map(({ bot }) => <ActivityInboxBotItemsReader key={botRefKey(bot)} bot={bot} onItems={onItems} />)}
      {entries.length > 0 ? (
        <section aria-label="Agents and bots" className="grid gap-2">
          <h2 className="text-xs text-muted-foreground">Agents and bots</h2>
          <div role="list" className="isolate">
            {entries.map((entry, index) => (
              <ActivityInboxEntryRow key={entry.key} entry={entry} isFirst={index === 0} selected={false} popoverOpen={open === entry.key} onPopoverOpenChange={(key, next) => setOpen(next ? key : null)} onClosePopover={() => setOpen(null)} onOpened={() => {}} onOpenThread={selectThread} />
            ))}
          </div>
        </section>
      ) : null}
    </>
  )
}
