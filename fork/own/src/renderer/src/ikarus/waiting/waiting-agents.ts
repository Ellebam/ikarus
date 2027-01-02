import { useMemo, useSyncExternalStore } from 'react'
import { botOfWorkspace } from '@/components/activity/inbox/activity-inbox-bot-workspace'
import type { AgentEntry } from '@/components/activity/inbox/activity-inbox-agent-entries'
import { activityThreadStatusId } from '@/components/activity/threads/activity-thread-presentation'
import type { AgentPaneThread } from '@/components/activity/threads/activity-thread-types'
import { useAllAgentPaneThreads } from '@/components/activity/threads/use-agent-pane-threads'
import { readBots, subscribeToBotChanges } from '@/lib/bot-catalog-snapshot'
import { useAppStore } from '@/store'

const WAITS: ReadonlySet<string> = new Set(['waiting', 'blocked', 'permission'])

/** An agent that asks, one at a permission, one that must be restarted, and a failure that nobody has seen. */
const needsPerson = (thread: AgentPaneThread): boolean => {
  const status = activityThreadStatusId(thread)
  return thread.migrationUnsupportedPtyId !== undefined || WAITS.has(status) || (status === 'failed' && thread.unread)
}

/** The inbox of Orca leaves out a worker that another agent started. Here it counts, because at a permission nobody else can help it. */
export function useWaitingAgents(): AgentEntry[] {
  const { allThreads } = useAllAgentPaneThreads({ inbox: true })
  const bots = useSyncExternalStore(subscribeToBotChanges, readBots)
  return useMemo(
    () =>
      allThreads.filter(needsPerson).map((thread) => ({
        kind: 'agent',
        key: `agent:${thread.paneKey}`,
        at: thread.latestTimestamp,
        thread,
        ask: true,
        todo: true,
        read: !thread.unread,
        bot: botOfWorkspace(useAppStore.getState(), bots, thread.worktree)
      })),
    [allThreads, bots]
  )
}
