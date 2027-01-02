import type { BoardQuestion } from '#shared/ikarus/board-answer'

// Nobody waits for a suggestion, so it stands below the questions. An agent marks one with this word at the start of the title.
const SUGGESTION = /^suggestion:\s*/i

export type Sorted = { questions: BoardQuestion[]; suggestions: BoardQuestion[] }

/** The oldest question stands first, because its agent waits longest. */
export function sortQuestions(all: readonly BoardQuestion[]): Sorted {
  const byAge = [...all].sort((a, b) => Number(a.posted) - Number(b.posted) || a.number - b.number)
  return {
    questions: byAge.filter(({ title }) => !SUGGESTION.test(title)),
    suggestions: byAge.filter(({ title }) => SUGGESTION.test(title))
  }
}

export const plainTitle = (title: string): string => title.replace(SUGGESTION, '')
