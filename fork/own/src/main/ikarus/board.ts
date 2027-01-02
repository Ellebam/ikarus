// Reads the questions of the board and sends an answer once. The tokens stay here, so no window sees them.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { answerForm, type BoardBridge, type BoardDraft, type BoardList, type BoardOutcome, type BoardQuestion } from '../../shared/ikarus/board-answer'

/** The name of the app as a sender. No website can have a name that ends in .invalid. */
export const APP_SENDER = 'https://app.ikarus.invalid'
const LOCAL_BOARD = 'http://127.0.0.1:8447'
const PATIENCE_MS = 15_000
const OUTCOMES: readonly string[] = ['stored', 'taken', 'removed', 'gone'] satisfies BoardOutcome[]

/** The address in board.json of our folder, the local board without that file, and null when the file holds no safe address. */
export function boardAddress(folder: string): string | null {
  let text: string
  try {
    text = readFileSync(join(folder, 'board.json'), 'utf8')
  } catch (error) {
    return (error as NodeJS.ErrnoException).code === 'ENOENT' ? LOCAL_BOARD : null
  }
  try {
    const { address } = JSON.parse(text)
    const url = new URL(address)
    const safe = url.protocol === 'https:' || (url.protocol === 'http:' && url.hostname === '127.0.0.1')
    return safe && url.href === `${url.origin}/` ? url.origin : null
  } catch {
    return null
  }
}

export function openBoard(address: string | null, patience = PATIENCE_MS): BoardBridge {
  const seen = new Map<number, { question: BoardQuestion; token: string }>()
  const ask = (path: string, form?: string): Promise<Response> =>
    fetch(`${address}${path}`, {
      method: form === undefined ? 'GET' : 'POST',
      headers: { Origin: APP_SENDER, ...(form !== undefined && { 'Content-Type': 'application/x-www-form-urlencoded' }) },
      body: form,
      redirect: 'error',
      signal: AbortSignal.timeout(patience)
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

  return { questions, answer }
}
