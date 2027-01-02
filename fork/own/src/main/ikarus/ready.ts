// Which programs of this computer are ready. The questions and the rules stand in programs.json, and ikarus doctor reads the same list.
import list from '../../shared/ikarus/programs.json'
import type { ProgramState, ReadyProgram } from '#shared/ikarus/ready'

type Rule = { text: string; state: ProgramState | 'next'; checked?: boolean }
type Question = { args: readonly string[]; closed?: boolean; unless?: readonly string[]; rules: readonly Rule[] }
type Program = { id: string; name: string; seconds: number; doors?: readonly string[]; env?: Record<string, string>; asks: readonly Question[] }
type Answer = { code: number | null; stdout: string; stderr: string }
/** Runs a program of this computer, or not when one of its doors is there. null: the program is not there. */
export type Ask = (program: string, args: readonly string[], options: { env: Record<string, string>; seconds: number; doors: readonly string[] }) => Promise<Answer | null>

/** Nothing listens on port 1, so a program answers from what it has saved. */
const SHUT = 'http://127.0.0.1:1'
const CLOSED = Object.fromEntries([
  ...['HTTPS_PROXY', 'HTTP_PROXY', 'ALL_PROXY', 'https_proxy', 'http_proxy', 'all_proxy'].map((name) => [name, SHUT]),
  ...['NO_PROXY', 'no_proxy'].map((name) => [name, ''])
])
const plain = (text: string): string => text.replace(/\s/g, '')

async function stateOf({ id, seconds: time, doors = [], env = {}, asks }: Program, ask: Ask): Promise<Omit<ReadyProgram, 'id' | 'name'>> {
  const end = Date.now() + time * 1000
  const left = () => Math.max(0, end - Date.now()) / 1000
  let before = ''
  for (const { args, closed, unless, rules } of asks) {
    if (unless) {
      const hosts = before.split('\n').filter((line) => /^[a-z0-9][\w.:-]*$/i.test(line))
      const answers = await Promise.all(hosts.map((host) => ask(id, [...unless, host], { env: { ...env, ...CLOSED }, seconds: left(), doors })))
      if (hosts.length === 0) return { state: 'no-answer' }
      // A host that does not answer may have a sign-in that the open question would renew.
      const first = answers.map((answer) => (answer?.code !== 0 ? 'no-answer' : /^\s*true\s*$/m.test(answer.stdout) ? 'ready' : undefined)).find(Boolean)
      if (first) return first === 'ready' ? { state: first, checked: false } : { state: first }
    }
    const answer = await ask(id, args, { env: { ...env, ...(closed ? CLOSED : {}) }, seconds: left(), doors })
    if (!answer) return { state: 'missing' }
    if (answer.code === null) return { state: 'no-answer' }
    before = `${answer.stdout}\n${answer.stderr}`.replaceAll('\r', '')
    const rule = rules.find(({ text }) => plain(before).includes(plain(text)))
    if (rule && rule.state !== 'next') return { state: rule.state, ...(rule.checked === undefined ? {} : { checked: rule.checked }) }
  }
  return { state: 'no-answer' }
}

/** Asks all programs side by side. The answer never holds what a program printed. */
export function readPrograms(ask: Ask): Promise<ReadyProgram[]> {
  return Promise.all(
    (list.programs as readonly Program[]).map(async (program) => ({
      id: program.id,
      name: program.name,
      ...(await stateOf(program, ask).catch(() => ({ state: 'no-answer' as const })))
    }))
  )
}
