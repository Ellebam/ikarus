// Keeps the number of a link until our window takes it, also when the app only starts because of the link.
import { ipcMain } from 'electron'
import { questionOf } from '#shared/ikarus/question-link'
import { onlyOurWindow } from './only-our-window'

let waiting: number | null = null

export const isQuestionLink = (link: string): boolean => questionOf(link) !== null

/** Takes the number of a link among the words that start or wake the app. `tell` reaches a window that is there already. */
export function takeQuestionLinks(words: readonly string[], tell?: (channel: string) => void): void {
  const number = words.map(questionOf).find((one) => one !== null)
  if (number === undefined) return
  waiting = number
  tell?.('ikarus:question:arrived')
}

export function registerQuestionLink(): void {
  ipcMain.handle('ikarus:question:take', (event) => {
    onlyOurWindow(event)
    const number = waiting
    waiting = null
    return number
  })
}
