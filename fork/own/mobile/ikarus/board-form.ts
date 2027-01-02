import type { BoardDraft, BoardOutcome, BoardQuestion } from '../../src/shared/ikarus/board-answer'

export type Row = { readonly key: number | 'all'; readonly title: string; readonly more?: string; readonly picked: boolean; readonly place?: number }
type Action = { readonly kind: string; readonly target: Record<string, unknown>; readonly text: string; readonly command: string }
type Table = { readonly headers: readonly string[]; readonly rows: readonly (readonly string[])[] }

const DRAWN = 'This question has a drawing that the app cannot show. Answer it on the page of the board.'
const PICTURES = 'This question has pictures that the app cannot show. Answer it on the page of the board.'
const OTHER = 'The app does not know this kind of question. Answer it on the page of the board.'

/** Why this question is not answered here, or null. Nobody shall answer what the app does not show. */
export function notHere({ context, images, input, actions }: BoardQuestion): string | null {
  if (context.startsWith('#!opendil/')) {
    return DRAWN
  }
  if (Array.isArray(images) && images.length > 0) {
    return PICTURES
  }
  const known = ['single', 'multiple', 'rank', 'number', 'range', 'text'].includes(input?.type ?? 'single')
  return actions || known ? null : OTHER
}

/** Each line of the table with the name of its column before each value. */
export function tableLines({ table }: BoardQuestion): string[] {
  const { headers, rows } = (table as Table | null | undefined) ?? { headers: [], rows: [] }
  return rows.map((row) => row.map((cell, at) => `${headers[at] ?? ''}: ${cell}`).join('\n'))
}

/** All that a press approves: the command, then its text, then each part of its target. */
function wholeAction({ command, text, target }: Action): string {
  const parts = Object.entries(target).map(([name, value]) => `${name}: ${String(value)}`)
  return [command, ...(text ? [text] : []), ...parts].join('\n')
}

export function rowsOf(question: BoardQuestion, draft: BoardDraft): Row[] {
  if (question.actions) {
    const rows: Row[] = (question.actions as Action[]).map((action, at) => ({
      key: at + 1,
      title: `Approve ${action.kind}`,
      more: wholeAction(action),
      picked: draft.action === at + 1
    }))
    return question.approve_all ? [...rows, { key: 'all', title: 'Approve all', picked: draft.action === 'all' }] : rows
  }
  const ranked = question.input?.type === 'rank'
  return question.options.map((title, at) => {
    const place = (draft.picks ?? []).indexOf(at + 1) + 1
    return { key: at + 1, title, picked: draft.choice === at + 1 || place > 0, ...(ranked && place > 0 && { place }) }
  })
}

/** The draft after a tap on a row. A second tap takes the choice back, so that a note alone can be sent. */
export function tapped(question: BoardQuestion, draft: BoardDraft, key: number | 'all'): BoardDraft {
  if (question.actions) {
    return { ...draft, action: draft.action === key ? undefined : key }
  }
  if (key === 'all') {
    return draft
  }
  if (question.input?.type === 'multiple' || question.input?.type === 'rank') {
    const picks = draft.picks ?? []
    return { ...draft, picks: picks.includes(key) ? picks.filter((pick) => pick !== key) : [...picks, key] }
  }
  return { ...draft, choice: draft.choice === key ? undefined : key }
}

/** A typed number. Nothing typed is no answer, and something else than a whole number never counts as nothing. */
export function typedNumber(text: string): number | undefined {
  const bare = text.trim()
  return bare === '' ? undefined : /^-?\d+$/.test(bare) ? Number(bare) : Number.NaN
}

export const OUTCOME_SAYS: Record<BoardOutcome, string> = {
  stored: 'The board has saved your answer.',
  taken: 'This question already had an answer. Yours was not saved.',
  removed: 'This question was removed before. Your answer was not saved.',
  gone: 'This question is no longer open. Your answer was not saved.',
  invalid: 'The board did not take this answer. Nothing was saved.',
  refused: 'The board does not let this app answer. Nothing was saved.',
  unclear: 'Your answer was sent, but no clear reply came back. Go back and look at the list before you send it again.',
  incomplete: 'Something is missing or does not fit. Nothing was sent.',
  'too-long': 'The note is too long. Nothing was sent.'
}

/** After these the question is closed. After the others the form stays with all that was typed. */
export const closesForm = (outcome: BoardOutcome): boolean => ['stored', 'taken', 'removed', 'gone'].includes(outcome)
