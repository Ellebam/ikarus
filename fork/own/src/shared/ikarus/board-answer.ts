// A question of the board and the form that answers it. The board counts options and actions from one.
export type BoardQuestion = {
  number: number
  title: string
  context: string
  options: string[]
  recommendation: string
  input: { type: 'single' | 'multiple' | 'rank' | 'number' | 'range' | 'text'; min?: number; max?: number }
  actions: unknown[] | null
  approve_all: boolean
  [more: string]: unknown
}

export type BoardDraft = { choice?: number; picks?: number[]; value?: number; from?: number; to?: number; action?: number | 'all'; note?: string }

/** What became of an answer. Only `stored` may be shown as saved. `unclear` means that it was sent and no clear reply came. */
export type BoardOutcome = 'stored' | 'taken' | 'removed' | 'gone' | 'invalid' | 'refused' | 'unclear' | 'incomplete' | 'too-long'

export type BoardList = { state: 'ready' | 'refused' | 'unreachable' | 'no-address'; questions: BoardQuestion[] }

/** What the window can ask for. It hands over a number and a draft, never an address or a token. */
export type BoardBridge = {
  questions: () => Promise<BoardList>
  answer: (number: number, draft: BoardDraft) => Promise<BoardOutcome>
}

const NOTE_LIMIT = 4000
const FORM_LIMIT = 16 * 1024
// What the form holds besides the note: the token and the choice. Kept free, so that the window says "too long" before it is sent.
const BESIDES = 256

const within = (value: unknown, low: number, high: number): value is number => Number.isInteger(value) && Number(value) >= low && Number(value) <= high

/** The fields of the chosen part, an empty list without a choice, or null when the choice does not fit the question. */
function chosen(question: BoardQuestion, draft: BoardDraft): [string, string][] | null {
  const { input, options } = question
  if (question.actions) {
    const { action } = draft
    if (action === undefined) return []
    const fits = action === 'all' ? question.approve_all === true : within(action, 1, question.actions.length)
    return fits ? [['action', String(action)]] : null
  }
  const type = input?.type ?? 'single'
  if (type === 'single') {
    if (draft.choice === undefined) return []
    return within(draft.choice, 1, options.length) ? [['choice', String(draft.choice)]] : null
  }
  if (type === 'multiple' || type === 'rank') {
    const picks = draft.picks ?? []
    if (!Array.isArray(picks)) return null
    if (picks.length === 0) return []
    const fits = picks.every((pick) => within(pick, 1, options.length)) && new Set(picks).size === picks.length
    return fits && (type === 'multiple' || picks.length === options.length) ? picks.map((pick) => ['value', String(pick)]) : null
  }
  if (type === 'number' || type === 'range') {
    const { min = 0, max = 0 } = input
    const values = type === 'number' ? [draft.value] : [draft.from, draft.to]
    // The board wants a place for the slider also with a note alone. Without `use` it does not count.
    if (values.every((value) => value === undefined)) return (type === 'number' ? [min] : [min, max]).map((value) => ['value', String(value)])
    if (!values.every((value) => within(value, min, max)) || Number(values[0]) > Number(values.at(-1))) return null
    return [...values.map((value): [string, string] => ['value', String(value)]), ['use', 'yes']]
  }
  return type === 'text' ? [] : null
}

/** The form for the board, or why the draft is not sent. */
export function answerForm(question: BoardQuestion, draft: BoardDraft, token: string): { form: string } | { problem: 'incomplete' | 'too-long' } {
  const note = draft?.note ?? ''
  const fields = draft !== null && typeof draft === 'object' && typeof note === 'string' && !note.includes('\0') ? chosen(question, draft) : null
  const counts = fields?.some(([name]) => name === 'choice' || name === 'action' || name === 'use') || (Boolean(fields?.length) && ['multiple', 'rank'].includes(question.input?.type))
  if (!fields || (!counts && note.trim() === '')) return { problem: 'incomplete' }
  const form = new URLSearchParams([['token', token], ...fields, ['note', note]]).toString()
  return [...note].length > NOTE_LIMIT || new URLSearchParams([['note', note]]).toString().length > FORM_LIMIT - BESIDES ? { problem: 'too-long' } : { form }
}
