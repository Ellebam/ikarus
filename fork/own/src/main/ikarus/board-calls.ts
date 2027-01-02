// The calls of our own window to the board. No other way into the app leads to them, see fork/test/board-window.test.mjs.
import { homedir } from 'node:os'
import { join } from 'node:path'
import { ipcMain } from 'electron'
import { BRAND } from '#shared/ikarus/brand'
import type { BoardBridge, BoardDraft } from '#shared/ikarus/board-answer'
import { boardAddress, noticeKey, openBoard } from './board'
import { boardPage } from './board-page'
import { boardPicture } from './board-picture'
import { onlyOurWindow } from './only-our-window'
import { registerQuestionLink } from './question-link'
import { questionsComeFrom } from './question-notices'

export function registerBoardCalls(): void {
  const folder = join(homedir(), BRAND.folders.user.replace('~/', ''))
  let address: string | null | undefined
  let board: BoardBridge = openBoard(null)
  ipcMain.handle('ikarus:board:questions', (event) => {
    onlyOurWindow(event)
    const now = boardAddress(folder)
    if (now !== address) {
      address = now
      board = openBoard(now)
    }
    return board.questions()
  })
  ipcMain.handle('ikarus:board:answer', (event, number: number, draft: BoardDraft) => {
    onlyOurWindow(event)
    return board.answer(number, draft)
  })
  ipcMain.handle('ikarus:board:page', (event) => {
    onlyOurWindow(event)
    return boardPage(boardAddress(folder))
  })
  ipcMain.handle('ikarus:board:picture', (event, number: number, position: number) => {
    onlyOurWindow(event)
    return boardPicture(boardAddress(folder), number, position)
  })
  registerQuestionLink()
  questionsComeFrom(() => openBoard(boardAddress(folder)).waiting(noticeKey))
}
