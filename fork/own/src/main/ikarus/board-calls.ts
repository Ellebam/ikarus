// The two calls of our own window to the board. No other way into the app leads to them, see fork/test/board-window.test.mjs.
import { homedir } from 'node:os'
import { join } from 'node:path'
import { ipcMain, type IpcMainInvokeEvent } from 'electron'
import { BRAND } from '#shared/ikarus/brand'
import type { BoardBridge, BoardDraft } from '#shared/ikarus/board-answer'
import { isFullTrustRendererSender } from '../ipc/renderer-requests/main-renderer-sender-trust'
import { boardAddress, openBoard } from './board'

/** Refuses a page inside the window, a guest page, a small side window and a window that the app did not register. */
function onlyOurWindow({ sender, senderFrame }: IpcMainInvokeEvent): void {
  if (!isFullTrustRendererSender(sender) || !senderFrame || senderFrame !== sender.mainFrame) {
    throw new Error('Only the window of Ikarus may ask the board')
  }
}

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
}
