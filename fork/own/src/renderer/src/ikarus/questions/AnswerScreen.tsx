import { useCallback, useEffect, useRef, useState } from 'react'
import { answerForm } from '#shared/ikarus/board-answer'
import type { BoardDraft, BoardOutcome, BoardQuestion } from '#shared/ikarus/board-answer'
import type { QuestionLinks } from '#shared/ikarus/question-link'
import { Button } from '@/components/ui/button'
import { Textarea } from '@/components/ui/textarea'
import { AnswerChoices } from './AnswerChoices'
import { BoardPageLink } from './BoardPageLink'
import { useCalm } from './calm'
import { dropDraft, keepDraft, readDraft } from './drafts'
import { QuestionPictures } from './QuestionPictures'
import { QuestionLine, QuestionText } from './QuestionText'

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
// After an unclear reply nobody can say whose answer the board has.
const SAID_AFTER_UNCLEAR: typeof SAID = {
  ...SAID,
  taken: 'This question already has an answer. It may be the one you sent before.',
  gone: 'This question is gone. The answer you sent before may have arrived.'
}
const CLOSED: readonly BoardOutcome[] = ['stored', 'taken', 'removed', 'gone']

type Pressed = BoardDraft['action']
// An answer on its way belongs to its question, not to the screen. Whoever leaves and comes back sees it again.
const underway = new Map<string, { reply: Promise<BoardOutcome>; pressed: Pressed }>()
// Questions with an answer that was sent and got no clear reply.
const unsure = new Set<string>()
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
  const [seen, setSeen] = useState<readonly number[]>([])
  // A picture that arrives moves the buttons.
  const { root, calm } = useCalm<HTMLDivElement>(`${busy} ${seen.length}`)
  const heading = useRef<HTMLHeadingElement>(null)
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
  // The keyboard goes on from the result and from the top of a new question. Enter does nothing at either.
  useEffect(() => {
    if (!busy && !outcome) return
    result.current?.focus({ preventScroll: true })
    result.current?.scrollIntoView({ block: 'nearest' })
  }, [busy, outcome])
  useEffect(() => heading.current?.focus({ preventScroll: true }), [])

  const closed = outcome !== null && CLOSED.includes(outcome)
  const elsewhere = needsBoardPage(question)
  const pictures = picturesOf(question)
  const locked = busy || closed
  const waits = locked || !calm || pictures.some((position) => !seen.includes(position))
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
        if (said === 'unclear') unsure.add(name)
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
  const long = 'problem' in form && form.problem === 'too-long'
  const said = outcome ?? (long ? 'too-long' : null)
  const actions = question.actions as Action[] | null
  const table = question.table as { headers: string[]; rows: string[][] } | null | undefined
  const note = draft.note ?? ''
  // The result of an approval stands at its button, so nothing has to scroll and no other button comes under the mouse.
  const at = busy || outcome ? pressed : undefined
  const line = (
    <p ref={result} tabIndex={-1} role="status" className="min-h-5 text-sm leading-5">{busy ? 'Sending' : said ? (unsure.has(name) ? SAID_AFTER_UNCLEAR : SAID)[said] : ''}</p>
  )

  return (
    <div ref={root} className="h-full min-h-0 overflow-y-auto">
    <article aria-labelledby="ikarus-question" className="mx-auto grid w-full max-w-2xl gap-5 px-4 py-6">
      <header className="grid gap-1">
        <p className="text-xs text-muted-foreground tabular-nums">Question {question.number}</p>
        <h1 ref={heading} tabIndex={-1} id="ikarus-question" className="text-lg leading-6 font-semibold wrap-anywhere"><QuestionLine>{question.title}</QuestionLine></h1>
      </header>
      {elsewhere ? (
        <>
          <p role="note" className="text-sm">This question has a document. Read and answer it on the board page.</p>
          <BoardPageLink find={links?.boardPage} />
        </>
      ) : (
        <>
          {question.context ? <QuestionText>{question.context}</QuestionText> : null}
          <fieldset disabled={!calm} className="contents">{pictures.length > 0 ? <QuestionPictures number={question.number} positions={pictures} load={links?.picture} onShown={onShown} /> : null}</fieldset>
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
                  <Button type="button" variant="outline" className="justify-self-start" disabled={waits || long} onClick={() => void submit({ note, action: index + 1 })}>
                    {approve(index + 1)} {index + 1}
                  </Button>
                  {at === index + 1 ? line : null}
                </section>
              ))}
              {question.approve_all ? (
                <Button type="button" variant="outline" className="justify-self-start" disabled={waits || long} onClick={() => void submit({ note, action: 'all' })}>
                  {approve('all')} all
                </Button>
              ) : null}
              {at === 'all' ? line : null}
            </div>
          ) : (
            <AnswerChoices question={question} draft={draft} change={change} disabled={locked || !calm} locked={locked} />
          )}
          <label className="grid gap-1.5 text-sm">
            <span className="text-muted-foreground">Your own words</span>
            <Textarea rows={3} value={note} readOnly={locked} onChange={(event) => change({ note: event.target.value })} />
          </label>
        </>
      )}
      {at === undefined ? line : null}
      <footer className="flex flex-wrap gap-2">
        {/* It keeps its place after the answer, so that Back does not come under the mouse. */}
        {elsewhere ? null : (
          <Button type="button" disabled={waits || !ready} onClick={() => void submit(words)}>
            {actions ? 'Send note without approval' : 'Send answer'}
          </Button>
        )}
        <Button type="button" variant="ghost" disabled={!calm} onClick={onClose}>Back</Button>
      </footer>
    </article>
    </div>
  )
}
