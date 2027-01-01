// Keeps the number of a link until our window takes it, also when the app only starts because of the link.
import { ipcMain } from 'electron'
import { questionOf } from '#shared/ikarus/question-link'
import { onlyOurWindow } from './only-our-window'

let waiting: number | null = null

/** Says whether the link was one of ours. `show` brings the window to the front and `tell` reaches it. */
export function takeQuestionLink(link: string, show: () => void, tell: (channel: string) => void): boolean {
  const number = questionOf(link)
  if (number === null) return false
  waiting = number
  show()
  tell('ikarus:question:arrived')
  return true
}

export function registerQuestionLink(): void {
  ipcMain.handle('ikarus:question:take', (event) => {
    onlyOurWindow(event)
    const number = waiting
    waiting = null
    return number
  })
}
