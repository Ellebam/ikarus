import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { ReactNode, RefObject } from 'react'
import type { BoardBridge, BoardList, BoardQuestion } from '#shared/ikarus/board-answer'
import type { QuestionLinks } from '#shared/ikarus/question-link'
import { Button } from '@/components/ui/button'
import { AnswerScreen } from './AnswerScreen'
import { BoardPageLink } from './BoardPageLink'
import { useCalm } from './calm'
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
    <li tabIndex={-1} data-question={question.number}>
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

type Place = { top: number; number: number | null }

/** Comes back to where the list was left. The keyboard waits at the row, where Enter does nothing, and Tab goes on into it. */
function ListScreen({ place, children }: { place: RefObject<Place>; children: ReactNode }) {
  const { root, calm } = useCalm<HTMLDivElement>()
  useLayoutEffect(() => {
    const { top, number } = place.current
    if (!root.current || number === null) return
    root.current.scrollTop = top
    const row = root.current.querySelector<HTMLElement>(`[data-question="${number}"]`) ?? root.current.querySelector('h1')
    row?.focus({ preventScroll: true })
  }, [place, root])
  return (
    <div ref={root} onScroll={(event) => (place.current.top = event.currentTarget.scrollTop)} className="h-full min-h-0 overflow-y-auto">
      <fieldset disabled={!calm} className="contents">{children}</fieldset>
    </div>
  )
}

export type NeedsYouPageProps = { board: BoardBridge | undefined; links?: Pick<QuestionLinks, 'boardPage' | 'picture'>; shown: number | null; show: (number: number | null) => void; onClose: () => void; waiting?: ReactNode }

/** Everything that waits for the person at this computer. */
export function NeedsYouPage({ board, links, shown, show, onClose, waiting }: NeedsYouPageProps) {
  const [list, setList] = useState<BoardList | null>(null)
  // The question stays on the screen while its answer is typed, also when a newer list no longer has it.
  const [open, setOpen] = useState<BoardQuestion | null>(null)
  const place = useRef<Place>({ top: 0, number: null })
  const latest = useRef(0)
  const wanted = useRef(shown)
  // A number that a list did not hold, and that list was asked for after the number came.
  const [gone, setGone] = useState<number | null>(null)
  const load = useCallback(async () => {
    if (!board) return
    const turn = ++latest.current
    const number = wanted.current
    const next = await board.questions().catch((): BoardList => ({ state: 'unreachable', questions: [] }))
    // A slow reply must not put an older list over a newer one.
    if (turn !== latest.current) return
    setList(next)
    if (next.state === 'ready') setGone(next.questions.some((one) => one.number === number) ? null : number)
  }, [board])
  // A link can name a question that is newer than the list.
  useEffect(() => {
    wanted.current = shown
    if (shown !== null) place.current.number = shown
    setGone(null)
    void load()
  }, [shown, load])
  useEffect(() => {
    const timer = setInterval(() => void load(), EVERY_MS)
    return () => clearInterval(timer)
  }, [load])
  useEffect(() => {
    if (shown === null) setOpen(null)
    else if (open?.number !== shown) setOpen(list?.questions.find(({ number }) => number === shown) ?? null)
  }, [shown, list, open])

  const saved = (number: number): void => {
    setList((now) => now && { ...now, questions: now.questions.filter((one) => one.number !== number) })
    void load()
  }

  if (!board) return <p className="p-6 text-sm">Questions are answered in the app on your own computer.</p>
  if (open && open.number === shown) return <AnswerScreen key={open.number} question={open} send={board.answer} links={links} onClose={() => show(null)} onSaved={() => saved(open.number)} />
  const { questions, suggestions } = sortQuestions(list?.questions ?? [])
  const missing = shown !== null && gone === shown && list?.state === 'ready'
  return (
    <ListScreen place={place}>
      <main aria-labelledby="ikarus-needs-you" className="mx-auto grid w-full max-w-2xl gap-5 px-4 py-6">
        <header className="flex items-center justify-between gap-3">
          <h1 tabIndex={-1} id="ikarus-needs-you" className="text-lg leading-6 font-semibold">Needs you</h1>
          <Button type="button" variant="ghost" onClick={onClose}>Close</Button>
        </header>
        {missing ? <p role="alert" className="text-sm">Question {shown} is not open any more.</p> : null}
        {list === null ? <p role="status" className="text-sm text-muted-foreground">Loading</p> : null}
        {list && list.state !== 'ready' ? <p role="status" className="text-sm">{SAID[list.state]}</p> : null}
        {list?.state === 'refused' ? <BoardPageLink find={links?.boardPage} /> : null}
        {list?.state === 'ready' && questions.length === 0 ? <p role="status" className="text-sm">The board has no question for you.</p> : null}
        <Part title="Questions" questions={questions} open={show} />
        {waiting}
        <Part title="Suggestions, nobody waits for these" questions={suggestions} open={show} />
      </main>
    </ListScreen>
  )
}
