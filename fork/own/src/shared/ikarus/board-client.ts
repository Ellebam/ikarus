// Reads the questions of the board and sends an answer once, for the Mac and the phone. The tokens stay in here.
import { answerForm, type BoardBridge, type BoardDraft, type BoardList, type BoardOutcome, type BoardQuestion } from './board-answer'

/** The name of the app as a sender. No website can have a name that ends in .invalid. */
export const APP_SENDER = 'https://app.ikarus.invalid'
const PATIENCE_MS = 15_000
const OUTCOMES: readonly string[] = ['stored', 'taken', 'removed', 'gone'] satisfies BoardOutcome[]

/** Ends a call after this time. The phone has no AbortSignal.timeout, and on the Mac the clock keeps no program open. */
function after(ms: number): AbortSignal {
  const end = new AbortController()
  const clock: unknown = setTimeout(() => end.abort(), ms)
  ;(clock as { unref?: () => void }).unref?.()
  return end.signal
}

/** Number and key of each open question, or null when the board gave no whole list. The caller makes the key, and the token stays in here. */
type Waiting = { waiting: (keyOf: (token: string) => string) => Promise<{ number: number; key: string }[] | null> }

export function openBoard(address: string | null, patience = PATIENCE_MS): BoardBridge & Waiting {
  const seen = new Map<number, { question: BoardQuestion; token: string }>()
  const ask = (path: string, form?: string): Promise<Response> =>
    fetch(`${address}${path}`, {
      method: form === undefined ? 'GET' : 'POST',
      headers: { Origin: APP_SENDER, ...(form !== undefined && { 'Content-Type': 'application/x-www-form-urlencoded' }) },
      body: form,
      redirect: 'error',
      signal: after(patience)
    })

  async function questions(): Promise<BoardList> {
    if (!address) return { state: 'no-address', questions: [] }
    try {
      const reply = await ask('/api/questions')
      if (reply.status === 403) return { state: 'refused', questions: [] }
      const list = (await reply.json()).questions as (BoardQuestion & { token: string })[]
      if (!reply.ok || !Array.isArray(list)) return { state: 'unreachable', questions: [] }
      const open = list.map(({ token, ...question }) => {
        seen.set(question.number, { question, token })
        return question
      })
      return { state: 'ready', questions: open }
    } catch {
      return { state: 'unreachable', questions: [] }
    }
  }

  async function answer(number: number, draft: BoardDraft): Promise<BoardOutcome> {
    const known = seen.get(number)
    if (!known) return 'gone'
    const made = answerForm(known.question, draft, known.token)
    if ('problem' in made) return made.problem
    try {
      const reply = await ask(`/api/answer/${number}`, made.form)
      if (reply.status === 403) return 'refused'
      if (reply.status === 400) return 'invalid'
      const said = await reply.json()
      return reply.ok && said.number === number && OUTCOMES.includes(said.outcome) ? said.outcome : 'unclear'
    } catch {
      return 'unclear'
    }
  }

  async function waiting(keyOf: (token: string) => string): Promise<{ number: number; key: string }[] | null> {
    const { state, questions: open } = await questions()
    const tokens = open.map(({ number }) => ({ number, token: seen.get(number)?.token }))
    if (state !== 'ready' || tokens.some(({ token }) => !token)) return null
    return tokens.map(({ number, token }) => ({ number, key: keyOf(token!) }))
  }

  return { questions, answer, waiting }
}
