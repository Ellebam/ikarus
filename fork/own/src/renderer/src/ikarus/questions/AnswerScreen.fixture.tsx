import { useEffect, useState } from 'react'
import type { ReactNode } from 'react'
import type { BoardBridge, BoardOutcome, BoardQuestion } from '#shared/ikarus/board-answer'
import type { QuestionLinks } from '#shared/ikarus/question-link'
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
// A drawn screenshot, twice as wide as the page.
const PICTURE = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="500"><rect width="1400" height="500" fill="#dbe7f3"/><text x="60" y="270" font-size="80" fill="#1d3b53">The calendar in May</text></svg>')}`
const LINKS = { boardPage: async () => 'https://board.example.com/', picture: async (_: number, position: number) => (position === 1 ? PICTURE : null) }
const LONG = 'a'.repeat(40)
const show = (more: Partial<BoardQuestion>, outcome: BoardOutcome = 'stored') => {
  const question = ask(more)
  return defineFixture({ render: () => inWindow(<AnswerScreen question={question} send={async () => outcome} links={LINKS} onClose={() => {}} />) })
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
export const marks = show({
  title: 'Should `calendar.json` move?',
  context: '## What happens\n\nFirst line\nsecond line with **weight** and `code`.\n\n- one\n- two\n\n[A page](https://example.com/page) and [another one](http://example.com/plain) and [a bad one](javascript:alert(1)).\n\n![A picture](https://example.com/picture.png)\n\nBefore <b>tags</b> after.\n\n<!-- a hidden remark -->\n\n[named]: https://example.com/hidden\n\n| Day | Who |\n| --- | --- |\n| Monday | **All** |',
  recommendation: '**Yes**, see https://example.com/why.',
  options: ['Move `calendar.json`', '1. Keep it, see [the page](https://example.com/keep)']
})
/** The first picture is there, the second did not come. */
export const pictures = show({ title: 'Is this page good?', images: [{ position: 1 }, { position: 2 }] })
export const elsewhere = show({ context: '#!opendil/v1\n<Text>One</Text>' })

function Live() {
  const { board, links } = (window as unknown as { ikarus: { board: BoardBridge; links: QuestionLinks } }).ikarus
  const [questions, setQuestions] = useState<BoardQuestion[]>([])
  const [number, setNumber] = useState(() => Number(new URLSearchParams(location.search).get('number')))
  useEffect(() => void board.questions().then((list) => setQuestions(list.questions)), [board])
  const question = questions.find((one) => one.number === number)
  return question ? <AnswerScreen key={number} question={question} send={board.answer} links={links} onClose={() => setNumber(0)} /> : <p>No question</p>
}
function Pair() {
  const [first, setFirst] = useState(true)
  const question = ask(first ? { number: 1, title: 'The first question?' } : { number: 2, title: 'The second question?' })
  return <><button type="button" onClick={() => setFirst(!first)}>Other question</button><AnswerScreen question={question} send={async () => 'stored'} onClose={() => {}} /></>
}
/** Hands in a second question at the same place, without a key. */
export const pair = defineFixture({ render: () => inWindow(<Pair />) })
/** With the questions of a board that a test hands in as window.ikarus. */
export const live = defineFixture({ render: () => inWindow(<Live />) })
