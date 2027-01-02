import { useEffect, useLayoutEffect, useRef, useState } from 'react'

const QUIET_MS = 600
const PRESSES = ['pointerdown', 'mousedown', 'keydown', 'keyup', 'click', 'auxclick'] as const

/**
 * Whoever goes on clicking, or holds a key down, still means what stood there before. So a new screen, or a new `state`
 * of it, takes a press only after a moment without one. Each press that comes too early starts the moment again.
 */
export function useCalm<T extends HTMLElement>(state?: unknown) {
  const root = useRef<T>(null)
  const [calm, setCalm] = useState(false)
  // A button that waits loses the keyboard, and gets it back.
  const had = useRef<Element | null>(null)
  useLayoutEffect(() => {
    const node = root.current
    let quiet = false
    // Whether the press under way began here and in quiet. One that began before never counts.
    let begun = false
    let timer: ReturnType<typeof setTimeout>
    const wait = (): void => {
      quiet = begun = false
      if (node?.contains(document.activeElement)) had.current = document.activeElement
      setCalm(false)
      clearTimeout(timer)
      timer = setTimeout(() => setCalm((quiet = true)), QUIET_MS)
    }
    /** Whether a press in quiet counts. Only the mouse counts its clicks, keys and a screen reader press without that. */
    const counts = (event: Event): boolean => {
      if (event instanceof KeyboardEvent) return event.key === 'Tab' || !event.repeat
      const { button, detail, type } = event as MouseEvent
      if (type === 'mousedown' && button === 0) begun = true
      return begun || button > 0 || detail === 0
    }
    const press = (event: Event): void => {
      // Enter and Space write in a text. A click that no person made comes from the page, such as an arrow key on an option.
      if (event instanceof KeyboardEvent ? event.key !== 'Tab' && (!['Enter', ' '].includes(event.key) || event.target instanceof HTMLTextAreaElement) : !event.isTrusted) return
      if (quiet && counts(event)) return
      event.preventDefault()
      event.stopPropagation()
      if (!quiet) wait()
    }
    wait()
    for (const name of PRESSES) node?.addEventListener(name, press, true)
    return () => {
      clearTimeout(timer)
      for (const name of PRESSES) node?.removeEventListener(name, press, true)
    }
  }, [state])
  useEffect(() => {
    if (calm && document.activeElement === document.body && had.current instanceof HTMLElement) had.current.focus({ preventScroll: true })
  }, [calm])
  return { root, calm }
}
