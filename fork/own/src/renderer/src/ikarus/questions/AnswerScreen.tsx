import { useCallback, useEffect, useRef, useState } from 'react'
import { answerForm } from '#shared/ikarus/board-answer'
import type { BoardDraft, BoardOutcome, BoardQuestion } from '#shared/ikarus/board-answer'
import type { QuestionLinks } from '#shared/ikarus/question-link'
import { Button } from '@/components/ui/button'
import { Textarea } from '@/components/ui/textarea'
import { AnswerChoices } from './AnswerChoices'
import { BoardPageLink } from './BoardPageLink'
import { dropDraft, keepDraft, readDraft } from './drafts'
import { QuestionPictures } from './QuestionPictures'
import { QuestionLine, QuestionText } from './QuestionText'

// A click meant for the page before must not land on a button of this one.
const SETTLE_MS = 600

const SAID: Record<BoardOutcome, string> = {
  stored: 'Saved.',
  taken: 'Not saved. This question already has an answer.',
  removed: 'Not saved. This question was removed.',
  gone: 'Not saved. This question is gone.',
  invalid: 'Not saved. The board did not accept this answer. Load the question again.',
  refused: 'Not saved. The board does not know this app yet. Answer on the board page.',
  unclear: 'No clear reply came, so this may or may not be saved. You can send again, the board takes only one answer.',
  incomplete: 'Choose an option or write an answer first.',
  'too-long': 'Not sent. The text is longer than the board takes.'
}
const CLOSED: readonly BoardOutcome[] = ['stored', 'taken', 'removed', 'gone']

type Pressed = BoardDraft['action']
// An answer on its way belongs to its question, not to the screen. Whoever leaves and comes back sees it again.
const underway = new Map<string, { reply: Promise<BoardOutcome>; pressed: Pressed }>()
const nameOf = ({ number, title }: BoardQuestion): string => `${number} ${title}`

type Action = { kind: string; target: Record<string, unknown>; text?: string; command: string }

/** A document needs the reader of the board. Nobody should answer a question without seeing all of it. */
const needsBoardPage = (question: BoardQuestion): boolean => question.context.startsWith('#!opendil/')
const picturesOf = ({ images }: BoardQuestion): number[] => (Array.isArray(images) ? images.map((_, index) => index + 1) : [])

function Table({ headers, rows }: { headers: string[]; rows: string[][] }) {
  return (
    <div className="overflow-x-auto rounded-md border border-border" tabIndex={0} role="region" aria-label="Table of this question">
      <table className="w-full text-left text-sm">
        <thead>
          <tr>{headers.map((cell, index) => <th key={index} className="border-b border-border px-3 py-2 font-medium"><QuestionLine>{cell}</QuestionLine></th>)}</tr>
        </thead>
        <tbody>
          {rows.map((row, index) => (
            <tr key={index}>{row.map((cell, place) => <td key={place} className="px-3 py-2 align-top"><QuestionLine>{cell}</QuestionLine></td>)}</tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

const CODE = 'overflow-x-auto rounded-md bg-muted px-3 py-2 font-mono text-xs leading-5 whitespace-pre-wrap wrap-anywhere'

export type AnswerScreenProps = {
  question: BoardQuestion
  send: (number: number, draft: BoardDraft) => Promise<BoardOutcome>
  links?: Pick<QuestionLinks, 'boardPage' | 'picture'>
  onClose: () => void
  onSaved?: () => void
}

/** One question of the board with its answer. Another question starts afresh, so no draft and no reply moves over to it. */
export function AnswerScreen(props: AnswerScreenProps) {
  return <OneQuestion key={nameOf(props.question)} {...props} />
}

/** "Saved" stands here only after the board said so. */
function OneQuestion({ question, send, links, onClose, onSaved }: AnswerScreenProps) {
  const [draft, setDraft] = useState(() => readDraft(question))
  const [outcome, setOutcome] = useState<BoardOutcome | null>(null)
  const name = nameOf(question)
  // Taken once. The answer can arrive before the effect below runs, and then the map no longer has it.
  const [way] = useState(() => underway.get(name))
  const [busy, setBusy] = useState(way !== undefined)
  const [pressed, setPressed] = useState<Pressed>(way?.pressed)
  const [settled, setSettled] = useState(false)
  const [seen, setSeen] = useState<readonly number[]>([])
  const onShown = useCallback((position: number) => setSeen((all) => (all.includes(position) ? all : [...all, position])), [])
  const result = useRef<HTMLParagraphElement>(null)
  useEffect(() => {
    let here = true
    void way?.reply.then((said) => {
      if (!here) return
      setBusy(false)
      setOutcome(said)
    })
    return () => {
      here = false
    }
  }, [way])
  // The buttons of an approval can stand far above the line with the result.
  useEffect(() => {
    if (outcome) result.current?.scrollIntoView({ block: 'nearest' })
  }, [outcome])
  useEffect(() => {
    const timer = setTimeout(() => setSettled(true), SETTLE_MS)
    return () => clearTimeout(timer)
  }, [])

  const closed = outcome !== null && CLOSED.includes(outcome)
  const elsewhere = needsBoardPage(question)
  const pictures = picturesOf(question)
  const locked = busy || closed
  const waits = locked || !settled || pictures.some((position) => !seen.includes(position))
  const change = (part: BoardDraft): void => {
    const next = { ...draft, ...part }
    setDraft(next)
    keepDraft(question, next)
    setOutcome(null)
  }
  const submit = async (whole: BoardDraft): Promise<void> => {
    if (underway.has(name)) return
    const reply = send(question.number, whole)
      .catch((): BoardOutcome => 'unclear')
      .then((said) => {
        underway.delete(name)
        if (said === 'stored') dropDraft(question)
        return said
      })
    underway.set(name, { reply, pressed: whole.action })
    setPressed(whole.action)
    setBusy(true)
    setOutcome(null)
    const said = await reply
    setBusy(false)
    setOutcome(said)
    if (said === 'stored') onSaved?.()
  }
  const approve = (action: Pressed): string => (outcome === 'stored' && (pressed === action || pressed === 'all') ? 'Approved' : 'Approve')
  const { action: _pressed, ...words } = draft
  const form = answerForm(question, words, '')
  const ready = 'form' in form
  const said = outcome ?? ('problem' in form && form.problem === 'too-long' ? 'too-long' : null)
  const actions = question.actions as Action[] | null
  const table = question.table as { headers: string[]; rows: string[][] } | null | undefined
  const note = draft.note ?? ''

  return (
    <div className="h-full min-h-0 overflow-y-auto">
    <article aria-labelledby="ikarus-question" className="mx-auto grid w-full max-w-2xl gap-5 px-4 py-6">
      <header className="grid gap-1">
        <p className="text-xs text-muted-foreground tabular-nums">Question {question.number}</p>
        <h1 id="ikarus-question" className="text-lg leading-6 font-semibold wrap-anywhere"><QuestionLine>{question.title}</QuestionLine></h1>
      </header>
      {elsewhere ? (
        <>
          <p role="note" className="text-sm">This question has a document. Read and answer it on the board page.</p>
          <BoardPageLink find={links?.boardPage} />
        </>
      ) : (
        <>
          {question.context ? <QuestionText>{question.context}</QuestionText> : null}
          {pictures.length > 0 ? <QuestionPictures number={question.number} positions={pictures} load={links?.picture} onShown={onShown} /> : null}
          {table ? <Table {...table} /> : null}
          {question.recommendation ? (
            <div className="border-l-2 border-border pl-3 text-sm leading-6 wrap-anywhere">
              <p className="text-xs text-muted-foreground">Recommendation</p>
              <QuestionText>{question.recommendation}</QuestionText>
            </div>
          ) : null}
          {actions ? (
            <div className="grid gap-4">
              {actions.map((action, index) => (
                <section key={index} aria-label={`Action ${index + 1}`} className="grid gap-2 rounded-md border border-border p-3">
                  <h2 className="text-sm font-medium">{index + 1}. {action.kind}</h2>
                  <dl className="grid gap-1 text-sm">
                    {Object.entries(action.target).map(([name, value]) => (
                      <div key={name} className="flex flex-wrap gap-x-2">
                        <dt className="text-muted-foreground">{name}</dt>
                        <dd className="min-w-0 wrap-anywhere">{String(value)}</dd>
                      </div>
                    ))}
                  </dl>
                  {action.text ? <pre className={CODE}>{action.text}</pre> : null}
                  <pre className={CODE}>{action.command}</pre>
                  <Button type="button" variant="outline" className="justify-self-start" disabled={waits} onClick={() => void submit({ note, action: index + 1 })}>
                    {approve(index + 1)} {index + 1}
                  </Button>
                </section>
              ))}
              {question.approve_all ? (
                <Button type="button" variant="outline" className="justify-self-start" disabled={waits} onClick={() => void submit({ note, action: 'all' })}>
                  {approve('all')} all
                </Button>
              ) : null}
            </div>
          ) : (
            <AnswerChoices question={question} draft={draft} change={change} disabled={locked} />
          )}
          <label className="grid gap-1.5 text-sm">
            <span className="text-muted-foreground">Your own words</span>
            <Textarea rows={3} value={note} readOnly={locked} onChange={(event) => change({ note: event.target.value })} />
          </label>
        </>
      )}
      <p ref={result} role="status" className="min-h-5 text-sm leading-5">{busy ? 'Sending' : said ? SAID[said] : ''}</p>
      <footer className="flex flex-wrap gap-2">
        {elsewhere || closed ? null : (
          <Button type="button" disabled={waits || !ready} onClick={() => void submit(words)}>
            {actions ? 'Send note without approval' : 'Send answer'}
          </Button>
        )}
        <Button type="button" variant="ghost" onClick={onClose}>Back</Button>
      </footer>
    </article>
    </div>
  )
}
