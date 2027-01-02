import { useEffect, useState } from 'react'
import type { ReactNode } from 'react'
import type { BoardBridge, BoardOutcome, BoardQuestion } from '#shared/ikarus/board-answer'
import { defineFixture } from '@/component-fixtures/component-fixture'
import { AnswerScreen } from './AnswerScreen'

const ask = (more: Partial<BoardQuestion>): BoardQuestion => ({
  number: 41,
  title: 'When should the new version go out?',
  context: 'All checks are green. The change touches two pages and no stored data.',
  recommendation: 'Tuesday morning, because somebody is there if it has to go back.',
  options: ['Tuesday morning', 'Friday evening, together with the larger change of the calendar and its new reminders', 'Not this week'],
  input: { type: 'single' },
  table: null,
  actions: null,
  approve_all: false,
  images: [],
  ...more
})
// As large as the window, less the edge of the frame around an example.
const inWindow = (page: ReactNode) => <div className="h-[calc(100dvh-2rem)] w-[calc(100vw-2rem)]">{page}</div>
const LONG = 'a'.repeat(40)
const show = (more: Partial<BoardQuestion>, outcome: BoardOutcome = 'stored') => {
  const question = ask(more)
  return defineFixture({ render: () => inWindow(<AnswerScreen question={question} send={async () => outcome} onClose={() => {}} />) })
}

export const single = show({})
export const multiple = show({ title: 'Which pages go first?', input: { type: 'multiple' } })
export const rank = show({ title: 'What matters most?', input: { type: 'rank' } })
export const number = show({ title: 'How many at once?', options: [], input: { type: 'number', min: 1, max: 10 } })
export const range = show({ title: 'Which hours are quiet?', options: [], input: { type: 'range', min: 0, max: 24 } })
export const words = show({ title: 'How should the page be called?', options: [], recommendation: '' })
export const table = show({ table: { headers: ['Day', 'Who is there', 'What else happens'], rows: [['Tuesday', 'Two people', 'Nothing'], ['Friday', 'Nobody after 16:00', 'The change of the calendar']] } })
export const approval = show({
  title: 'Merge these two changes?',
  options: [],
  recommendation: 'Approve all.',
  approve_all: true,
  actions: [1, 2].map((n) => ({
    kind: 'merge',
    target: { forge: 'github', repository: 'github.com/example/calendar', pull_request: n, branch: 'main', head: LONG, base: LONG },
    text: '',
    command: `gh pr merge ${n} --repo github.com/example/calendar --merge --match-head-commit ${LONG}`
  }))
})
export const elsewhere = show({ context: '#!opendil/v1\n<Text>One</Text>' })

function Live() {
  const board = (window as unknown as { ikarus: { board: BoardBridge } }).ikarus.board
  const [questions, setQuestions] = useState<BoardQuestion[]>([])
  const [number, setNumber] = useState(() => Number(new URLSearchParams(location.search).get('number')))
  useEffect(() => void board.questions().then((list) => setQuestions(list.questions)), [board])
  const question = questions.find((one) => one.number === number)
  return question ? <AnswerScreen key={number} question={question} send={board.answer} onClose={() => setNumber(0)} /> : <p>No question</p>
}
/** With the questions of a board that a test hands in as window.ikarus. */
export const live = defineFixture({ render: () => inWindow(<Live />) })
