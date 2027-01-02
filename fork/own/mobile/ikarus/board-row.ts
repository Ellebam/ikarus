import { ListChecks } from 'lucide-react-native'
import type { BoardList, BoardQuestion } from '../../src/shared/ikarus/board-answer'
import { openBoard } from '../../src/shared/ikarus/board-client'
import type { MobileSettingsMenuItem } from '../src/settings/mobile-settings-menu'
import { keptBoard } from './board'

// The number of a tapped notice waits here, because the screen takes nothing from its address.
let asked: number | null = null

/** The way to the board in the settings. */
export function boardRow(push: (route: string) => void): MobileSettingsMenuItem {
  const onPress = () => {
    asked = null
    push('/ikarus/board')
  }
  return { id: 'board', label: 'Board', icon: ListChecks, onPress }
}

/** The way from a notice. It stays shut when the board says that no open question has this number. */
export async function openQuestion(number: number, push: (route: '/ikarus/board') => void): Promise<void> {
  const { state, questions } = await openBoard(await keptBoard()).questions()
  if (state !== 'ready' || questions.some((question) => question.number === number)) {
    asked = number
    push('/ikarus/board')
  }
}

/** The question of the tapped notice, once. Without an answer of the board the number waits for the next list. */
export function askedQuestion({ state, questions }: BoardList): BoardQuestion | null {
  if (state !== 'ready') {
    return null
  }
  const number = asked
  asked = null
  return questions.find((question) => question.number === number) ?? null
}
