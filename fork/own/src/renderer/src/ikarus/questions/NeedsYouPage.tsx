import { useCallback, useEffect, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import type { BoardBridge, BoardList, BoardQuestion } from '#shared/ikarus/board-answer'
import { Button } from '@/components/ui/button'
import { AnswerScreen } from './AnswerScreen'
import { QuestionLine } from './QuestionText'
import { plainTitle, sortQuestions } from './sort-questions'

const EVERY_MS = 15_000

// What the page says while it has no list. An old list never stands there as if it were new.
const SAID: Record<Exclude<BoardList['state'], 'ready'>, string> = {
  refused: 'The board does not know this app yet. Answer on the board page.',
  unreachable: 'The board is not reachable. Nothing is sent until it is back.',
  'no-address': 'The address of the board is not safe to use. Look at board.json in the folder of Ikarus.'
}

function Row({ question, open }: { question: BoardQuestion; open: (number: number) => void }) {
  return (
    <li>
      <button type="button" onClick={() => open(question.number)} className="flex min-h-11 w-full flex-col gap-0.5 rounded-md border border-border px-3 py-2.5 text-left hover:bg-accent/60">
        <span className="text-sm leading-5 font-medium wrap-anywhere"><QuestionLine inButton>{plainTitle(question.title)}</QuestionLine></span>
        <span className="text-xs text-muted-foreground wrap-anywhere tabular-nums">
          {[`Question ${question.number}`, question.plot].filter(Boolean).join(' · ')}
        </span>
      </button>
    </li>
  )
}

function Part({ title, questions, open }: { title: string; questions: BoardQuestion[]; open: (number: number) => void }) {
  if (questions.length === 0) return null
  return (
    <section aria-label={title} className="grid gap-2">
      <h2 className="text-xs text-muted-foreground">{title}</h2>
      <ul className="grid gap-2">{questions.map((question) => <Row key={question.number} question={question} open={open} />)}</ul>
    </section>
  )
}

export type NeedsYouPageProps = { board: BoardBridge | undefined; boardPage?: () => Promise<string | null>; shown: number | null; show: (number: number | null) => void; onClose: () => void; waiting?: ReactNode }

/** Everything that waits for the person at this computer. */
export function NeedsYouPage({ board, boardPage, shown, show, onClose, waiting }: NeedsYouPageProps) {
  const [list, setList] = useState<BoardList | null>(null)
  // The question stays on the screen while its answer is typed, also when a newer list no longer has it.
  const [open, setOpen] = useState<BoardQuestion | null>(null)
  const latest = useRef(0)
  const load = useCallback(async () => {
    if (!board) return
    const turn = ++latest.current
    const next = await board.questions().catch((): BoardList => ({ state: 'unreachable', questions: [] }))
    // A slow reply must not put an older list over a newer one.
    if (turn === latest.current) setList(next)
  }, [board])
  useEffect(() => {
    void load()
    const timer = setInterval(() => void load(), EVERY_MS)
    return () => clearInterval(timer)
  }, [load])
  const [page, setPage] = useState<string | null>(null)
  const refused = list?.state === 'refused'
  useEffect(() => {
    if (refused) void boardPage?.().then(setPage, () => setPage(null))
  }, [refused, boardPage])
  useEffect(() => {
    if (shown === null) setOpen(null)
    else if (open?.number !== shown) setOpen(list?.questions.find(({ number }) => number === shown) ?? null)
  }, [shown, list, open])

  if (!board) return <p className="p-6 text-sm">Questions are answered in the app on your own computer.</p>
  const back = (): void => {
    show(null)
    void load()
  }
  if (open && open.number === shown) return <AnswerScreen key={open.number} question={open} send={board.answer} onClose={back} onSaved={() => void load()} />
  const { questions, suggestions } = sortQuestions(list?.questions ?? [])
  const missing = shown !== null && list?.state === 'ready'
  return (
    <div className="h-full min-h-0 overflow-y-auto">
      <main aria-labelledby="ikarus-needs-you" className="mx-auto grid w-full max-w-2xl gap-5 px-4 py-6">
        <header className="flex items-center justify-between gap-3">
          <h1 id="ikarus-needs-you" className="text-lg leading-6 font-semibold">Needs you</h1>
          <Button type="button" variant="ghost" onClick={onClose}>Close</Button>
        </header>
        {missing ? <p role="alert" className="text-sm">Question {shown} is not open any more.</p> : null}
        {list === null ? <p role="status" className="text-sm text-muted-foreground">Loading</p> : null}
        {list && list.state !== 'ready' ? <p role="status" className="text-sm">{SAID[list.state]}</p> : null}
        {refused && page ? <a href={page} target="_blank" rel="noopener noreferrer" className="flex min-h-11 items-center rounded-md border border-border px-3 py-2.5 text-sm font-medium hover:bg-accent/60">Open the board page</a> : null}
        {list?.state === 'ready' && questions.length === 0 ? <p role="status" className="text-sm">The board has no question for you.</p> : null}
        <Part title="Questions" questions={questions} open={show} />
        {waiting}
        <Part title="Suggestions, nobody waits for these" questions={suggestions} open={show} />
      </main>
    </div>
  )
}
