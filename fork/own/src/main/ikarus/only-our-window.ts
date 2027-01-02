import type { IpcMainInvokeEvent } from 'electron'
import { isFullTrustRendererSender } from '../ipc/renderer-requests/main-renderer-sender-trust'

/** Refuses a page inside the window, a guest page, a small side window and a window that the app did not register. */
export function onlyOurWindow({ sender, senderFrame }: IpcMainInvokeEvent): void {
  if (!isFullTrustRendererSender(sender) || !senderFrame || senderFrame !== sender.mainFrame) {
    throw new Error('Only the window of Ikarus may ask the board')
  }
}
