// What a page of the app sees as window.ikarus. The main process looks at each caller again.
import { contextBridge, ipcRenderer } from 'electron'
import type { BoardBridge } from '../../../shared/ikarus/board-answer'
import type { QuestionLinks } from '../../../shared/ikarus/question-link'

const board: BoardBridge = {
  questions: () => ipcRenderer.invoke('ikarus:board:questions'),
  answer: (number, draft) => ipcRenderer.invoke('ikarus:board:answer', number, draft)
}
const links: QuestionLinks = {
  take: () => ipcRenderer.invoke('ikarus:question:take'),
  onArrive: (ring) => void ipcRenderer.on('ikarus:question:arrived', () => ring()),
  boardPage: () => ipcRenderer.invoke('ikarus:board:page'),
  picture: (number, position) => ipcRenderer.invoke('ikarus:board:picture', number, position)
}

contextBridge.exposeInMainWorld('ikarus', { board, links })
