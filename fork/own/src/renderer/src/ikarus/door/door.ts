// The one way into our own pages. It keeps the page before and the question that a link asked for.
import { useSyncExternalStore } from 'react'
import { useAppStore } from '@/store/index'
import type { TopLevelView } from '#shared/ui-chrome/ui-chrome-types'
import type { BoardBridge } from '#shared/ikarus/board-answer'
import type { QuestionLinks } from '#shared/ikarus/question-link'
import { isMainWindow } from '@/lib/workspace/ownership/window-ownership-identity'

/** Only a window of the app on this computer has it. A page for another computer has none, so nobody answers there. */
export const ikarus = (): { board: BoardBridge; links: QuestionLinks } | undefined => (window as unknown as { ikarus?: { board: BoardBridge; links: QuestionLinks } }).ikarus
export const ikarusIsHere = (): boolean => ikarus() !== undefined && isMainWindow()

let before: TopLevelView = 'terminal'
let question: number | null = null
const listeners = new Set<() => void>()

export function showQuestion(number: number | null): void {
  question = number
  for (const tell of listeners) tell()
}

export const useShownQuestion = (): number | null =>
  useSyncExternalStore(
    (tell) => {
      listeners.add(tell)
      return () => listeners.delete(tell)
    },
    () => question
  )

export function openIkarus(number: number | null = null): void {
  const { activeView, setActiveView } = useAppStore.getState()
  if (activeView !== 'ikarus') before = activeView
  showQuestion(number)
  setActiveView('ikarus')
}

export function closeIkarus(): void {
  useAppStore.getState().setActiveView(before)
}

export function followLinks(): void {
  const links = ikarusIsHere() ? ikarus()?.links : undefined
  if (!links) return
  const pull = async (): Promise<void> => {
    // At the start the app first puts back the page of the last time. A number that is taken earlier would be lost under it.
    if (!useAppStore.getState().persistedUIReady) return
    const number = await links.take().catch(() => null)
    if (number !== null) openIkarus(number)
  }
  links.onArrive(() => void pull())
  useAppStore.subscribe((now, old) => {
    if (now.persistedUIReady && !old.persistedUIReady) void pull()
  })
  void pull()
}
