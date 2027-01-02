import { useEffect, useMemo, useRef, useState } from 'react'
import { Stack, useRouter } from 'expo-router'
import { Keyboard, ScrollView, View, type ScrollViewInstance } from 'react-native'
import { useSafeAreaInsets } from 'react-native-safe-area-context'
import type { BoardList, BoardQuestion } from '../../../src/shared/ikarus/board-answer'
import { openBoard } from '../../../src/shared/ikarus/board-client'
import { ListRow } from '../../src/components/list/ListGroup'
import { ConfirmModal } from '../../src/components/sheets/ConfirmModal'
import { useHoldScreen } from '../../src/navigation/use-hold-screen'
import {
  SettingsEmptyRow,
  SettingsNavBar,
  SettingsNote,
  SettingsSection,
  settingsScreenStylesSheet
} from '../../src/settings/settings-screen-frame'
import { spacing } from '../../src/theme/mobile-theme'
import { useThemedStyles } from '../../src/theme/themed-styles'
import { Button } from '../../src/ui/components/Button'
import { TextField } from '../../src/ui/components/TextField'
import { boardAddress, dropBoard, keepBoard, keptBoard } from '../../ikarus/board'
import { OUTCOME_SAYS } from '../../ikarus/board-form'
import { BoardQuestionForm } from '../../ikarus/board-question'
import { askedQuestion } from '../../ikarus/board-row'

const SAYS = {
  unreachable: 'The board cannot be reached. Is the private network of this phone on?',
  refused: 'This address does not let the app read questions. The board has to know the app first.',
  'no-address': 'No address of a board is kept.'
}

const ASKS = {
  leave: { title: 'Discard this answer?', message: 'What you chose and wrote here is gone then.', confirmLabel: 'Discard', cancelLabel: 'Keep editing' },
  remove: { title: 'Remove this board?', message: 'The app forgets the address. Questions and answers stay on the board.', confirmLabel: 'Remove', cancelLabel: 'Cancel' }
}

/** Belongs to the app and not to a computer. It takes nothing from the address that opened it. */
export default function BoardScreen() {
  const router = useRouter()
  const insets = useSafeAreaInsets()
  const frame = useThemedStyles(settingsScreenStylesSheet)
  const [address, setAddress] = useState<string | null>(null)
  const [changing, setChanging] = useState(false)
  const [typed, setTyped] = useState('')
  const [wrong, setWrong] = useState(false)
  const [round, setRound] = useState(0)
  const [list, setList] = useState<BoardList | null>(null)
  const [picked, setPicked] = useState<BoardQuestion | null>(null)
  const [said, setSaid] = useState<string | null>(null)
  const [half, setHalf] = useState(false)
  const [asking, setAsking] = useState<keyof typeof ASKS | null>(null)
  // A swipe and the Back of the phone ask too.
  useHoldScreen(half, () => setAsking('leave'))
  const board = useMemo(() => openBoard(address), [address])
  const scroll = useRef<ScrollViewInstance>(null)
  const writing = useRef(false)
  // The system only keeps the first line of a long note above the keyboard. Note and button are the end of the form.
  const follow = () => {
    if (writing.current) {
      scroll.current?.scrollToEnd()
    }
  }

  useEffect(() => {
    void keptBoard().then(setAddress)
  }, [])
  useEffect(() => {
    const shown = Keyboard.addListener('keyboardDidShow', follow)
    return () => shown.remove()
  }, [])
  useEffect(() => {
    let current = true
    setList(null)
    if (address !== null) {
      void board.questions().then((read) => {
        if (current) {
          setList(read)
          setPicked(askedQuestion(read))
        }
      })
    }
    return () => {
      current = false
    }
  }, [address, board, round])

  const save = () => {
    const next = boardAddress(typed)
    setWrong(next === null)
    if (next !== null) {
      void keepBoard(next).catch(() => undefined)
      setAddress(next)
      setChanging(false)
    }
  }
  const change = () => {
    setSaid(null)
    setTyped('')
    setWrong(false)
    setChanging(true)
  }
  const askAgain = (words: string | null) => {
    writing.current = false
    setHalf(false)
    setPicked(null)
    setSaid(words)
    setRound(round + 1)
  }

  const remove = () => {
    void dropBoard().catch(() => undefined)
    setSaid(null)
    setTyped('')
    setAddress(null)
  }

  const typeAddress = (
    <View style={{ gap: spacing.lg }}>
      <TextField
        label="Address of your board"
        value={typed}
        onChangeText={setTyped}
        error={wrong ? 'Type an address that starts with https:// and ends after the name.' : undefined}
        placeholder="https://"
        autoCapitalize="none"
        autoCorrect={false}
        keyboardType="url"
        onSubmitEditing={save}
      />
      <Button variant="primary" label="Use this board" onPress={save} />
      {address !== null ? <Button variant="tertiary" label="Cancel" onPress={() => setChanging(false)} /> : null}
    </View>
  )
  const openQuestions = (
    <>
      {said !== null ? <SettingsNote alert>{said}</SettingsNote> : null}
      <SettingsSection first title="Open questions">
        {list?.state === 'ready' && list.questions.length > 0 ? (
          list.questions.map((question) => (
            <ListRow key={question.number} title={question.title} subtitle={`Number ${question.number}`} wrapTitle navigates onPress={() => setPicked(question)} />
          ))
        ) : (
          <SettingsEmptyRow>{list === null ? 'Asking the board' : list.state === 'ready' ? 'No open question' : 'Could not be read'}</SettingsEmptyRow>
        )}
      </SettingsSection>
      {list !== null && list.state !== 'ready' ? <SettingsNote error>{SAYS[list.state]}</SettingsNote> : null}
      <SettingsSection title={address ?? undefined}>
        <ListRow title="Ask again" onPress={() => askAgain(null)} />
        <ListRow title="Use another board" onPress={change} />
        <ListRow title="Remove this board" onPress={() => setAsking('remove')} />
      </SettingsSection>
    </>
  )
  return (
    <View style={[frame.container, { paddingTop: insets.top }]}>
      <Stack.Screen options={{ headerShown: false }} />
      <SettingsNavBar title="Board" onBack={() => (picked === null ? router.back() : half ? setAsking('leave') : askAgain(null))} />
      {/* Not the frame of the settings, because there the first tap on a button only closes the keyboard. */}
      <ScrollView
        ref={scroll}
        onContentSizeChange={follow}
        keyboardShouldPersistTaps="handled"
        keyboardDismissMode="on-drag"
        automaticallyAdjustKeyboardInsets
        contentContainerStyle={[frame.scrollContent, { paddingBottom: insets.bottom + spacing.xl }]}
      >
        {address === null || changing ? typeAddress : picked === null ? openQuestions : (
          <BoardQuestionForm key={picked.number} question={picked} page={address} answer={board.answer} onNote={(on) => { writing.current = on; follow() }} onHalf={setHalf} onClosed={(outcome) => askAgain(OUTCOME_SAYS[outcome])} />
        )}
      </ScrollView>
      {asking !== null ? (
        <ConfirmModal visible destructive {...ASKS[asking]} onConfirm={() => (asking === 'leave' ? askAgain(null) : remove())} onCancel={() => setAsking(null)} />
      ) : null}
    </View>
  )
}
