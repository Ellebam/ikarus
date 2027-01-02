import { useLayoutEffect, useRef, useState } from 'react'

const QUIET_MS = 600
const PRESSES = ['pointerdown', 'mousedown', 'keydown', 'keyup', 'click'] as const

/**
 * Whoever goes on clicking, or holds a key down, still means what stood there before. So a new screen, or a new `state`
 * of it, takes a press only after a moment without one. Each press that comes too early starts the moment again.
 */
export function useCalm<T extends HTMLElement>(state?: unknown) {
  const root = useRef<T>(null)
  const [calm, setCalm] = useState(false)
  useLayoutEffect(() => {
    const node = root.current
    let quiet = false
    // Whether the press under way began here and in quiet. One that began before never counts.
    let begun = false
    let timer: ReturnType<typeof setTimeout>
    const wait = (): void => {
      quiet = begun = false
      setCalm(false)
      clearTimeout(timer)
      timer = setTimeout(() => setCalm((quiet = true)), QUIET_MS)
    }
    const press = (event: Event): void => {
      // Keys write in a text. A click that no person made comes from a part of the page, such as an arrow key on an option.
      if (event instanceof KeyboardEvent ? !['Enter', ' '].includes(event.key) || event.target instanceof HTMLTextAreaElement : !event.isTrusted) return
      if (quiet && event.type.endsWith('down')) begun = true
      // Only the mouse counts its clicks. Keys and a screen reader press without that, and not on a screen that is gone.
      if (quiet && (begun || !(event as UIEvent).detail)) return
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
  return { root, calm }
}
