import { useCallback, useEffect, useState } from 'react'
import type { QuestionLinks } from '#shared/ikarus/question-link'
import { Button } from '@/components/ui/button'

type PictureProps = { number: number; position: number; load?: QuestionLinks['picture']; onShown: (position: number) => void }

function Picture({ number, position, load, onShown }: PictureProps) {
  // undefined while it loads, null when it did not come.
  const [source, setSource] = useState<string | null | undefined>()
  const [large, setLarge] = useState(false)
  const fetchIt = useCallback(() => {
    setSource(undefined)
    void (load?.(number, position) ?? Promise.resolve(null)).then(setSource, () => setSource(null))
  }, [load, number, position])
  useEffect(fetchIt, [fetchIt])
  const name = `Picture ${position}`
  if (source === null) {
    return (
      <p role="alert" className="flex flex-wrap items-center gap-2 text-sm">
        {name} did not load. You can answer when you have seen it.
        <Button type="button" variant="outline" onClick={fetchIt}>Try again</Button>
      </p>
    )
  }
  if (!source) return <p role="status" className="text-sm text-muted-foreground">Loading {name.toLowerCase()}</p>
  return (
    <button type="button" aria-pressed={large} aria-label={`${name}, ${large ? 'fit to the page' : 'show in full size'}`} onClick={() => setLarge(!large)} className="block max-h-[80dvh] min-h-11 w-full overflow-auto rounded-md border border-border text-left">
      <img src={source} alt={name} onLoad={() => onShown(position)} onError={() => setSource(null)} className={large ? 'max-w-none' : 'max-w-full'} />
    </button>
  )
}

/** The screenshots of a question, in the order of the agent that asks. */
export function QuestionPictures({ number, positions, load, onShown }: Omit<PictureProps, 'position'> & { positions: number[] }) {
  return <div className="grid gap-3">{positions.map((position) => <Picture key={position} number={number} position={position} load={load} onShown={onShown} />)}</div>
}
