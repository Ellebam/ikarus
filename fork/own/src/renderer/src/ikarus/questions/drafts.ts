import type { BoardDraft, BoardQuestion } from '#shared/ikarus/board-answer'

// What was typed stays on this computer until the board has stored the answer, also when the window closes.
const key = (question: BoardQuestion): string => `ikarus.draft.${question.number}`

export function readDraft(question: BoardQuestion): BoardDraft {
  try {
    const kept = JSON.parse(localStorage.getItem(key(question)) ?? 'null')
    // Another board can use the same number, so the title has to fit too.
    return kept?.title === question.title && kept.draft && typeof kept.draft === 'object' ? kept.draft : {}
  } catch {
    return {}
  }
}

export function keepDraft(question: BoardQuestion, draft: BoardDraft): void {
  try {
    localStorage.setItem(key(question), JSON.stringify({ title: question.title, draft }))
  } catch {
    // A full store only costs the copy. The text still stands in the window.
  }
}

export function dropDraft(question: BoardQuestion): void {
  localStorage.removeItem(key(question))
}
