import { useEffect, useRef, useState } from 'react'
import { Keyboard, View } from 'react-native'
import type { BoardBridge, BoardDraft, BoardOutcome, BoardQuestion } from '../../src/shared/ikarus/board-answer'
import { ListRow } from '../src/components/list/ListGroup'
import { openExternalLink } from '../src/platform/external-links/external-link'
import { SettingsNote, SettingsSection } from '../src/settings/settings-screen-frame'
import { spacing } from '../src/theme/mobile-theme'
import { Button } from '../src/ui/components/Button'
import { TextField } from '../src/ui/components/TextField'
import { begun, closesForm, explained, noteLabel, notHere, OUTCOME_SAYS, rowsOf, sendAnswer, stays, tableLines, tapped, typedNumber, whatIsWrong } from './board-form'

const HINTS: Record<string, string> = { multiple: 'Tap all that fit.', rank: 'Tap them in your order, the first one first.' }

/** One open question with its form. The draft lives here and nowhere else. */
export function BoardQuestionForm({ question, page, answer, onNote, onHalf, onClosed }: {
  question: BoardQuestion
  /** The address of the board. It opens the page with all questions, because a single one has no address. */
  page: string
  answer: BoardBridge['answer']
  /** Says whether the note is being written. */
  onNote: (on: boolean) => void
  /** Says whether a started answer would be lost. */
  onHalf: (half: boolean) => void
  onClosed: (outcome: BoardOutcome) => void
}) {
  const [draft, setDraft] = useState<BoardDraft>({})
  const [low, setLow] = useState('')
  const [high, setHigh] = useState('')
  const [problem, setProblem] = useState<string | null>(null)
  const [sending, setSending] = useState(false)
  const sent = useRef(false)
  const elsewhere = notHere(question)
  const { type, min, max } = question.input ?? { type: 'single' }
  const rows = rowsOf(question, draft)
  const half = begun(draft, low, high)
  useEffect(() => onHalf(half), [half, onHalf])
  const change = <Value,>(set: (value: Value) => void) => (value: Value) => {
    set(value)
    setProblem(stays)
  }
  const edit = change(setDraft)
  const numbers = !question.actions && (type === 'number' || type === 'range')

  const send = async () => {
    Keyboard.dismiss()
    // A second tap comes before the button is drawn grey.
    if (sent.current) {
      return
    }
    sent.current = true
    setSending(true)
    const value = type === 'number' ? { value: typedNumber(low) } : type === 'range' ? { from: typedNumber(low), to: typedNumber(high) } : {}
    const whole = { ...draft, ...value }
    const said = await sendAnswer(page, answer, question, whole)
    sent.current = false
    setSending(false)
    if (closesForm(said)) {
      onClosed(said)
    } else {
      setProblem(said === 'incomplete' ? whatIsWrong(question, whole) : OUTCOME_SAYS[said])
    }
  }

  return (
    <>
      <SettingsSection first title={`Number ${question.number}`}>
        <ListRow title={question.title} wrapTitle />
        {explained(question) ? <ListRow title={question.context} wrapTitle /> : null}
        {elsewhere === null ? tableLines(question).map((line, at) => <ListRow key={`line-${at}`} title={line} wrapTitle />) : null}
        {question.recommendation ? <ListRow title="Recommended" subtitle={question.recommendation} subtitleLines={0} /> : null}
      </SettingsSection>
      {elsewhere !== null ? (
        <SettingsSection footer={elsewhere}>
          <ListRow title="Open the page of the board" accent onPress={() => void openExternalLink(page)} />
        </SettingsSection>
      ) : (
        <>
          {rows.length > 0 ? (
            <SettingsSection title="Your answer" footer={question.actions ? undefined : HINTS[type]}>
              {rows.map(({ key, title, more, picked, place }) => (
                <ListRow
                  key={key}
                  title={title}
                  wrapTitle
                  subtitle={more}
                  subtitleMono
                  subtitleLines={0}
                  value={place === undefined ? undefined : String(place)}
                  selected={picked}
                  onPress={() => edit(tapped(question, draft, key))}
                />
              ))}
            </SettingsSection>
          ) : null}
          <View style={{ gap: spacing.lg, paddingTop: spacing.lg }}>
            {numbers ? (
              <TextField label={`${type === 'range' ? 'From, at least' : 'A number from'} ${min} ${type === 'range' ? '' : `to ${max}`}`.trim()} value={low} onChangeText={change(setLow)} keyboardType="numbers-and-punctuation" />
            ) : null}
            {numbers && type === 'range' ? (
              <TextField label={`To, at most ${max}`} value={high} onChangeText={change(setHigh)} keyboardType="numbers-and-punctuation" />
            ) : null}
            <TextField
              label={noteLabel(question)}
              value={draft.note ?? ''}
              onChangeText={(note) => edit({ ...draft, note })}
              onFocus={() => onNote(true)}
              onBlur={() => onNote(false)}
              multiline
            />
            <Button variant="primary" label={sending ? 'Sending' : 'Send answer'} loading={sending} disabled={sending} onPress={() => void send()} />
          </View>
          {problem !== null ? <SettingsNote error>{problem}</SettingsNote> : null}
        </>
      )}
    </>
  )
}
