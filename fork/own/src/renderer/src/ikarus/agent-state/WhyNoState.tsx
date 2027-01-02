import { useSyncExternalStore } from 'react'

type Row = { agent: string; reason?: string }
let reasons = new Map<string, string>()
const readers = new Set<() => void>()
const subscribe = (reader: () => void) => {
  readers.add(reader)
  return () => void readers.delete(reader)
}

/** Keeps the reasons of the newest reading. A reading that failed changes nothing. */
export function rememberReasons(rows: readonly Row[] | null | undefined): void {
  if (!rows) return
  reasons = new Map(rows.flatMap(({ agent, reason }) => (reason ? [[agent, reason] as const] : [])))
  for (const reader of readers) reader()
}

/** One sentence under a program whose state does not come through a hook. */
export function WhyNoState({ agent }: { agent: string }) {
  const reason = useSyncExternalStore(subscribe, () => reasons.get(agent))
  return reason ? <p className="text-xs text-muted-foreground">{reason}</p> : null
}
