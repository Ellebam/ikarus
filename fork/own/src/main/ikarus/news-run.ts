// A run that news from GitHub started. It opens a chat of its own, and nothing of it goes anywhere else.
import type { AutomationRun } from '#shared/automations/history/automation-run'

const LONGEST_TITLE = 80
type Run = Pick<AutomationRun, 'event' | 'title'>

export const isOfNews = (run: Pick<Run, 'event'>): boolean => run.event?.source === 'github'

/** Why a rule with this target is not started by news. Without a word of the rule its result goes to the normal chat. */
export function whyNotAlone(target: unknown): string | undefined {
  const { runsIn, resultsTo }: { runsIn?: unknown; resultsTo?: unknown } = { ...(target ?? {}) }
  return runsIn === 'new' && resultsTo === 'none'
    ? undefined
    : 'News from GitHub start a bot only when the rule opens a new chat and sends its result nowhere'
}

/** Also holds for a run by hand, a second run and a rule that was changed in between. */
export function keepNewsAlone(run: Pick<Run, 'event'>, target: unknown): void {
  const why = isOfNews(run) ? whyNotAlone(target) : undefined
  if (why) {
    throw new Error(why)
  }
}

/** The plain title of the news, such as `acme/tool#5: The login breaks`. */
export function titleOfRun({ event, title }: Run): string {
  if (event?.source !== 'github') {
    return title
  }
  const words = (event.text ?? '').split('\n').map((line) => line.replace(/[\p{C}\s]+/gu, ' ').trim())
  const first = [...(words.find(Boolean) ?? '')].slice(0, LONGEST_TITLE).join('')
  return [event.subject ?? event.place ?? title, first].filter(Boolean).join(': ')
}
