import { useId, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import type { BoardDraft, BoardQuestion } from '#shared/ikarus/board-answer'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group'
import { Slider } from '@/components/ui/slider'
import { QuestionLine } from './QuestionText'

export type ChoiceProps = { question: BoardQuestion; draft: BoardDraft; change: (part: BoardDraft) => void; disabled: boolean; locked: boolean }

const ROW = 'flex min-h-10 cursor-pointer items-start gap-3 rounded-md border border-border px-3 py-2.5 text-sm leading-5 wrap-anywhere hover:bg-accent/60'

function Single({ question, draft, change, disabled }: ChoiceProps) {
  const id = useId()
  const box = useRef<HTMLDivElement>(null)
  const clear = (): void => {
    change({ choice: undefined })
    // The button goes away, and the keyboard goes on from the options.
    box.current?.focus({ preventScroll: true })
  }
  return (
    <div ref={box} tabIndex={-1} className="grid gap-2">
      <RadioGroup aria-label="Options" disabled={disabled} value={draft.choice === undefined ? '' : String(draft.choice)} onValueChange={(value) => change({ choice: Number(value) })}>
        {question.options.map((option, index) => (
          <label key={index} htmlFor={`${id}-${index}`} className={ROW}>
            <RadioGroupItem id={`${id}-${index}`} value={String(index + 1)} className="mt-0.5" />
            <span className="min-w-0"><QuestionLine inButton>{option}</QuestionLine></span>
          </label>
        ))}
      </RadioGroup>
      {draft.choice === undefined ? null : (
        <Button type="button" variant="ghost" size="sm" className="justify-self-start" disabled={disabled} onClick={clear}>
          Clear choice
        </Button>
      )}
    </div>
  )
}

function Multiple({ question, draft, change, disabled }: ChoiceProps) {
  const id = useId()
  const picks = draft.picks ?? []
  return (
    <div role="group" aria-label="Options" className="grid gap-2">
      {question.options.map((option, index) => {
        const place = index + 1
        return (
          <label key={place} htmlFor={`${id}-${place}`} className={ROW}>
            <Checkbox
              id={`${id}-${place}`}
              className="mt-0.5"
              disabled={disabled}
              checked={picks.includes(place)}
              onCheckedChange={(on) => change({ picks: (on ? [...picks, place] : picks.filter((pick) => pick !== place)).sort((a, b) => a - b) })}
            />
            <span className="min-w-0"><QuestionLine inButton>{option}</QuestionLine></span>
          </label>
        )
      })}
    </div>
  )
}

function Use({ label, on, set, disabled }: { label: string; on: boolean; set: (on: boolean) => void; disabled: boolean }): ReactNode {
  const id = useId()
  return (
    <label htmlFor={id} className="flex min-h-8 cursor-pointer items-center gap-2 text-sm">
      <Checkbox id={id} checked={on} disabled={disabled} onCheckedChange={(next) => set(next === true)} />
      {label}
    </label>
  )
}

function Rank({ question, draft, change, disabled }: ChoiceProps) {
  // What was set before it was switched off.
  const [before, setBefore] = useState(() => question.options.map((_, index) => index + 1))
  const order = draft.picks?.length ? draft.picks : before
  const use = (on: boolean): void => {
    setBefore(order)
    change({ picks: on ? order : undefined })
  }
  const move = (from: number, to: number): void => {
    const next = [...order]
    next.splice(to, 0, ...next.splice(from, 1))
    change({ picks: next })
  }
  return (
    <div className="grid gap-2">
      <ol aria-label="Order, first is best" className="grid gap-2">
        {order.map((place, index) => {
          const option = question.options[place - 1]
          return (
            <li key={place} className="flex items-center gap-3 rounded-md border border-border px-3 py-2 text-sm leading-5">
              <span className="w-4 shrink-0 text-muted-foreground tabular-nums">{index + 1}</span>
              <span className="min-w-0 flex-1 wrap-anywhere"><QuestionLine inButton>{option}</QuestionLine></span>
              <span className="flex shrink-0 gap-1">
                <Button type="button" variant="outline" size="sm" aria-label={`Move up: ${option}`} disabled={disabled || index === 0} onClick={() => move(index, index - 1)}>
                  Up
                </Button>
                <Button type="button" variant="outline" size="sm" aria-label={`Move down: ${option}`} disabled={disabled || index === order.length - 1} onClick={() => move(index, index + 1)}>
                  Down
                </Button>
              </span>
            </li>
          )
        })}
      </ol>
      <Use label="Use this order" on={Boolean(draft.picks?.length)} disabled={disabled} set={use} />
    </div>
  )
}

function Scale({ question, draft, change, disabled, locked }: ChoiceProps) {
  const { type, min = 0, max = 0 } = question.input
  const range = type === 'range'
  const used = range ? draft.from !== undefined : draft.value !== undefined
  // What was set before it was switched off.
  const [before, setBefore] = useState(range ? [min, max] : [min])
  const values = range ? [draft.from ?? before[0], draft.to ?? before[1]] : [draft.value ?? before[0]]
  const set = (next: number[]): void => change(range ? { from: next[0], to: next[1] } : { value: next[0] })
  const use = (on: boolean): void => {
    setBefore(values)
    if (on) set(values)
    else change({ value: undefined, from: undefined, to: undefined })
  }
  return (
    <div className="grid gap-3">
      <p className="text-sm tabular-nums">{used ? values.join(' to ') : 'Nothing chosen yet'}</p>
      <Slider className="py-2" min={min} max={max} step={1} value={values} disabled={locked} thumbLabels={range ? ['From', 'To'] : ['Value']} onValueChange={set} />
      <div className="flex justify-between text-xs text-muted-foreground tabular-nums">
        <span>{min}</span>
        <span>{max}</span>
      </div>
      <Use label={`Use ${values.join(' to ')}`} on={used} disabled={disabled} set={use} />
    </div>
  )
}

export function AnswerChoices(props: ChoiceProps) {
  const type = props.question.input?.type ?? 'single'
  if (type === 'number' || type === 'range') return <Scale {...props} />
  if (type === 'text' || props.question.options.length === 0) return null
  if (type === 'multiple') return <Multiple {...props} />
  return type === 'rank' ? <Rank {...props} /> : <Single {...props} />
}
