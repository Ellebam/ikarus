// What a page of the app sees as window.ikarus. The main process looks at each caller again.
import { contextBridge, ipcRenderer } from 'electron'
import type { BoardBridge } from '../../../shared/ikarus/board-answer'

const board: BoardBridge = {
  questions: () => ipcRenderer.invoke('ikarus:board:questions'),
  answer: (number, draft) => ipcRenderer.invoke('ikarus:board:answer', number, draft)
}

contextBridge.exposeInMainWorld('ikarus', { board })
