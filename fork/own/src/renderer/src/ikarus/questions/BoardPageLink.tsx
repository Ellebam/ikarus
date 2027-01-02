import { useEffect, useState } from 'react'
import type { QuestionLinks } from '#shared/ikarus/question-link'

/** Leads to the board page of today, for what the app cannot show or send. Without an address it is not there. */
export function BoardPageLink({ find }: { find?: QuestionLinks['boardPage'] }) {
  const [page, setPage] = useState<string | null>(null)
  useEffect(() => {
    void find?.().then(setPage, () => setPage(null))
  }, [find])
  return page ? <a href={page} target="_blank" rel="noopener noreferrer" className="flex min-h-11 items-center rounded-md border border-border px-3 py-2.5 text-sm font-medium hover:bg-accent/60">Open the board page</a> : null
}
