// The questions of Ikarus to GitHub, asked through the program gh of the user and with its sign-in.
// GitHub counts no question whose answer is the same as last time, so each one carries the mark of the last answer.

type Answer = { mark: string; body: unknown }
/** So many answers are kept for the next question. Those that were not asked for the longest time go first. */
const KEPT = 300

const QUESTIONS =
  /^(?:user|repos\/[\w-]+\/(?!\.\.?$)[\w.-]+|repositories\/\d+(?:\/pulls\/\d+|\/(?:issues|pulls)(?:\/comments)?\?[\w=&]+)?)$/

const textOf = (error: unknown, name: 'stdout' | 'stderr'): string => {
  const text: unknown = typeof error === 'object' && error !== null ? Reflect.get(error, name) : ''
  return typeof text === 'string' ? text : ''
}

/** What gh said about a question that failed, in one line. */
export const whyNotRead = (error: unknown): string =>
  (textOf(error, 'stderr').trim() || (error instanceof Error ? error.message : String(error)))
    .split('\n')[0]
    .slice(0, 200)

export class GitHubQuestions {
  /** All questions, and those that GitHub counts. */
  asked = 0
  paid = 0
  private readonly last = new Map<string, Answer>()

  get kept(): number {
    return this.last.size
  }

  /** `run` gives back what gh prints. For an unchanged answer gh fails, and its text stands at the error. */
  constructor(private readonly run: (words: string[]) => Promise<string>) {}

  async ask(path: string): Promise<unknown> {
    if (!QUESTIONS.test(path)) {
      throw new Error(`Ikarus does not ask GitHub for ${path}`)
    }
    const last = this.last.get(path)
    const words = ['api', '--method', 'GET', '--include', path]
    this.asked += 1
    let text: string
    try {
      text = await this.run(last ? [...words, '-H', `If-None-Match: ${last.mark}`] : words)
    } catch (error) {
      text = textOf(error, 'stdout')
      if (!last || !/^HTTP\/\S+ 304\b/.test(text)) {
        throw error
      }
      this.keep(path, last)
      return last.body
    }
    this.paid += 1
    const end = /\r?\n\r?\n/.exec(text)
    if (!end || !/^HTTP\/\S+ 200\b/.test(text)) {
      throw new Error('GitHub gave an answer that Ikarus cannot read')
    }
    let body: unknown
    try {
      body = JSON.parse(text.slice(end.index + end[0].length))
    } catch {
      // The error of the parser would quote the answer.
      throw new Error('GitHub gave an answer that Ikarus cannot read')
    }
    const mark = /^etag:\s*(\S.*?)\s*$/im.exec(text.slice(0, end.index))?.[1]
    // A single pull request is asked once, so its answer is not kept.
    if (mark && !/\/pulls\/\d+$/.test(path)) {
      this.keep(path, { mark, body })
    } else {
      this.last.delete(path)
    }
    return body
  }

  private keep(path: string, answer: Answer): void {
    this.last.delete(path)
    this.last.set(path, answer)
    if (this.last.size > KEPT) {
      this.last.delete(this.last.keys().next().value ?? '')
    }
  }
}
