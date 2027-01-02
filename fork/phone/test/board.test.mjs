// The screen for the board belongs to the app itself. No page of a computer can use it, move it or speak in its name.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import path from 'node:path'
import test from 'node:test'
import { release, tree } from './release.mjs'

const skip = { skip: tree ? false : 'needs IKARUS_TREE' }
const store = new Map()
globalThis.store = store
const open = (kind) =>
  release(kind, {
    '@react-native-async-storage/async-storage': 'export default { getItem: async (key) => store.get(key) ?? null, setItem: async (key, value) => void store.set(key, value), removeItem: async (key) => void store.delete(key) }'
  })
const code = (file) => readFileSync(path.join(tree, 'mobile', file), 'utf8')

test('the board is a whole https address and nothing more', skip, async () => {
  const { boardAddress, keepBoard, keptBoard } = await open('prod')('ikarus/board.ts')
  assert.equal(boardAddress(' https://board.ikarus.ae '), 'https://board.ikarus.ae')
  assert.equal(boardAddress('board.ikarus.ae:8447/'), 'https://board.ikarus.ae:8447')
  for (const typed of ['', 'http://board.ikarus.ae', 'https://board.ikarus.ae/x', 'https://a:b@board.ikarus.ae', 'https://board.ikarus.ae?x', 'https://board.ikarus.ae/#x', 'javascript://board.ikarus.ae', 'http://127.0.0.1:8447', 'https://localhost']) {
    assert.equal(boardAddress(typed), null, typed)
  }
  await keepBoard('https://board.ikarus.ae')
  assert.equal(await keptBoard(), 'https://board.ikarus.ae')
  store.set('ikarus:board', 'http://somebody.else')
  assert.equal(await keptBoard(), null, 'a stored address is checked again')
})
const QUESTION = { number: 7, title: 'Which colour?', context: '', options: ['Red', 'Blue', 'Green'], recommendation: '', input: { type: 'single' }, actions: null, approve_all: false }

test('the phone reads and answers the board with the calls of the Mac, without the clock that it lacks', skip, async (t) => {
  const clock = AbortSignal.timeout
  AbortSignal.timeout = undefined
  t.after(() => (AbortSignal.timeout = clock))
  const { openBoard } = await open('prod')('../src/shared/ikarus/board-client.ts')
  const calls = []
  globalThis.fetch = async (...call) => (calls.push(call), Response.json(call[1].method === 'GET' ? { questions: [{ ...QUESTION, token: 'secret' }] } : { number: 7, outcome: 'stored' }))
  const board = openBoard('https://board.ikarus.ae')
  assert.deepEqual(await board.questions(), { state: 'ready', questions: [QUESTION] })
  assert.equal(await board.answer(7, { choice: 2, note: 'ä & 🙂' }), 'stored')
  assert.deepEqual(calls.map(([address, { method, headers, redirect, body }]) => [address, method, headers.Origin, redirect, body]), [
    ['https://board.ikarus.ae/api/questions', 'GET', 'https://app.ikarus.invalid', 'error', undefined],
    ['https://board.ikarus.ae/api/answer/7', 'POST', 'https://app.ikarus.invalid', 'error', 'token=secret&choice=2&note=%C3%A4+%26+%F0%9F%99%82']
  ])
  globalThis.fetch = (_, { signal }) => new Promise((_, no) => signal.addEventListener('abort', () => no(signal.reason)))
  const silent = openBoard('https://board.ikarus.ae', 20)
  const wait = setTimeout(() => {}, 5000)
  assert.deepEqual(await silent.questions(), { state: 'unreachable', questions: [] }, 'a silent board ends the wait')
  clearTimeout(wait)
})
test('a tap picks, a second tap takes back, and the form of the board fits each draft', skip, async () => {
  const load = open('prod')
  const { rowsOf, tapped, typedNumber } = await load('ikarus/board-form.ts')
  const { answerForm } = await load('../src/shared/ikarus/board-answer.ts')
  const taps = (question, ...keys) => keys.reduce((draft, key) => tapped(question, draft, key), {})
  const sends = (question, draft) => answerForm(question, draft, 't').form ?? answerForm(question, draft, 't').problem
  const kind = (type, more) => ({ ...QUESTION, input: { type, ...more } })
  assert.equal(sends(QUESTION, taps(QUESTION, 1, 3)), 'token=t&choice=3&note=')
  assert.equal(sends(QUESTION, { ...taps(QUESTION, 1, 1), note: 'later' }), 'token=t&note=later')
  assert.equal(sends(kind('multiple'), taps(kind('multiple'), 1, 2, 3, 2)), 'token=t&value=1&value=3&note=')
  assert.equal(sends(kind('rank'), taps(kind('rank'), 3, 1, 2)), 'token=t&value=3&value=1&value=2&note=')
  assert.deepEqual(rowsOf(kind('rank'), taps(kind('rank'), 3, 1)).map(({ picked, place }) => [picked, place]), [[true, 2], [false, undefined], [true, 1]])
  const number = kind('number', { min: 1, max: 9 })
  assert.deepEqual(['4', ' 4 ', '', '4.5', 'four', '-2'].map(typedNumber), [4, 4, undefined, Number.NaN, Number.NaN, -2])
  assert.equal(sends(number, { value: typedNumber('4') }), 'token=t&value=4&use=yes&note=')
  assert.equal(sends(number, { value: typedNumber('four'), note: 'see here' }), 'incomplete', 'a typo is never dropped beside a note')
  assert.equal(sends(number, { value: typedNumber(''), note: 'see here' }), 'token=t&value=1&note=see+here')
})
test('the app says what is wrong with an answer and names the field for it', skip, async () => {
  const load = open('prod')
  const { noteLabel, whatIsWrong } = await load('ikarus/board-form.ts')
  const { answerForm } = await load('../src/shared/ikarus/board-answer.ts')
  const kind = (type, more) => ({ ...QUESTION, input: { type, ...more } })
  const number = kind('number', { min: 1, max: 9 })
  const range = kind('range', { min: 7, max: 19 })
  for (const [question, draft, words] of [
    [number, { value: 99 }, /a whole number from 1 to 9/],
    [number, { value: Number.NaN }, /a whole number from 1 to 9/],
    [range, { from: 15, to: 10 }, /first number is larger than the second/],
    [range, { from: 15 }, /both numbers/],
    [range, { from: 1, to: 9 }, /two whole numbers from 7 to 19/],
    [kind('rank'), { picks: [2] }, /all of them/],
    [QUESTION, {}, /Choose or write/]
  ]) {
    assert.deepEqual(answerForm(question, draft, 't'), { problem: 'incomplete' })
    assert.match(whatIsWrong(question, draft), words)
    assert.match(whatIsWrong(question, draft), /Nothing was sent\.$/)
  }
  const empty = { ...QUESTION, options: [] }
  assert.equal(noteLabel(empty), 'Your answer')
  for (const more of [QUESTION, number, range, kind('multiple'), { ...empty, actions: [{}] }]) assert.equal(noteLabel(more), 'Note')
})
test('a press shows all that it approves, and what the app cannot show is not answered here', skip, async () => {
  const { closesForm, notHere, OUTCOME_SAYS, rowsOf, tableLines, tapped } = await open('prod')('ikarus/board-form.ts')
  const push = { kind: 'push', text: '', command: 'ikarus deliver --push-only', target: { branch: 'task-1', head: 'aaaa' } }
  const note = { kind: 'pr-comment', text: 'First line\nlast line', command: 'gh pr comment 7', target: { pull_request: 7 } }
  const two = { ...QUESTION, options: [], actions: [push, note], approve_all: true }
  const rows = rowsOf(two, tapped(two, {}, 2))
  assert.deepEqual(rows.map(({ key, picked }) => [key, picked]), [[1, false], [2, true], ['all', false]])
  assert.deepEqual(rows.map(({ more }) => more), ['ikarus deliver --push-only\nbranch: task-1\nhead: aaaa', 'gh pr comment 7\nFirst line\nlast line\npull_request: 7', undefined])
  assert.deepEqual(rowsOf({ ...two, approve_all: false }, {}).map(({ key }) => key), [1, 2])
  assert.deepEqual(tableLines({ ...QUESTION, table: { headers: ['a', 'b'], rows: [['1', '2'], ['3', '4']] } }), ['a: 1\nb: 2', 'a: 3\nb: 4'])
  assert.deepEqual(tableLines({ ...QUESTION, table: null }), [])
  for (const fits of [QUESTION, two, { ...QUESTION, images: [] }]) assert.equal(notHere(fits), null)
  for (const strange of [{ context: '#!opendil/v1\n<Card/>' }, { images: [{ position: 1 }] }, { input: { type: 'colour' } }]) assert.match(notHere({ ...QUESTION, ...strange }), /page of the board/)
  for (const [outcome, words] of Object.entries(OUTCOME_SAYS)) assert.equal(/has saved your answer/.test(words), outcome === 'stored', outcome)
  assert.equal(closesForm('unclear'), false, 'what was typed stays when nobody knows what became of it')
  assert.match(code('ikarus/board-question.tsx'), /subtitle=\{more\}\s+subtitleMono\s+subtitleLines=\{0\}/, 'no command is cut')
  assert.match(code('ikarus/board-question.tsx'), /openExternalLink\(page\)/, 'a way leads to the page of the board')
})
test('a page that asks for the board is refused', skip, async () => {
  const load = open('prod')
  const { BRIDGE_NATIVE_VERB_NAMES } = await load('src/mobile-web-shell/bridge/native-capabilities/bridge-native-verbs.ts')
  const { createNativeVerbServer } = await load('src/mobile-web-shell/native-capabilities/bridge-host-native-verbs.ts')
  const { appActParamsSchema } = await load('src/mobile-web-shell/bridge/app-page/bridge-app-page.ts')
  const { pageMayWriteStorageKey } = await load('src/mobile-web-shell/page-storage/page-storage-keys.ts')
  const served = []
  const asks = createNativeVerbServer({ granted: [...BRIDGE_NATIVE_VERB_NAMES, 'native.board.read', 'native.board.answer'], serveVerb: async (verb) => void served.push(verb) })
  for (const verb of ['native.board.read', 'native.board.answer']) await assert.rejects(asks('1', verb, { number: 7 }), { name: 'BridgeNativeVerbRefusedError' }, verb)
  assert.deepEqual(served, [])
  for (const action of ['board', 'answer', 'answer-board']) assert.equal(appActParamsSchema.safeParse({ action, number: 7 }).success, false, action)
  for (const pathname of ['/', '/h/a', '/ikarus/board']) assert.equal(pageMayWriteStorageKey('ikarus:board', 'a', { pathname }, { storage: {}, storageOversize: [] }, true), false, pathname)
})
test('the screen is drawn by the app, stands in the settings and takes nothing from its address', skip, () => {
  const screen = code('app/ikarus/board.tsx')
  assert.doesNotMatch(screen, /SearchParams|useURL|usePathname|useSegments|WebView|MobileWebShell/)
  // A keyboard lies over the button and over the sentence that says what is wrong.
  assert.match(screen, /keyboardDismissMode="on-drag"/)
  assert.match(code('ikarus/board-question.tsx'), /const send = async \(\) => \{\s+Keyboard\.dismiss\(\)/)
  // The board of before stays until another one is saved.
  assert.match(screen, /const change = \(\) => \{\s+setSaid\(null\)\s+setTyped\(''\)\s+setWrong\(false\)\s+setChanging\(true\)\s+\}/)
  assert.match(screen, /label="Cancel" onPress=\{\(\) => setChanging\(false\)\}/)
  assert.match(code('src/settings/mobile-settings-menu-items.ts'), /\.\.\.boardRow\(push\)/)
  assert.match(code('ikarus/board-row.ts'), /push\('\/ikarus\/board'\)/)
})
test('the note and its button stay above the keyboard', skip, () => {
  const screen = code('app/ikarus/board.tsx')
  const form = code('ikarus/board-question.tsx')
  // The keyboard comes up and the note grows a line: both times the end of the form is shown, but only while the note is written.
  assert.match(screen, /const follow = \(\) => \{\s+if \(writing\.current\) \{\s+scroll\.current\?\.scrollToEnd\(\)/)
  assert.match(screen, /Keyboard\.addListener\('keyboardDidShow', follow\)/)
  assert.match(screen, /onContentSizeChange=\{follow\}/)
  assert.match(screen, /const askAgain = \(words: string \| null\) => \{\s+writing\.current = false/)
  assert.match(form, /onFocus=\{\(\) => onNote\(true\)\}\s+onBlur=\{\(\) => onNote\(false\)\}\s+multiline/)
})
test('a board that is off gets nothing, and the app says so and keeps the answer', skip, async () => {
  const { closesForm, OUTCOME_SAYS, sendAnswer } = await open('prod')('ikarus/board-form.ts')
  const { openBoard } = await open('prod')('../src/shared/ikarus/board-client.ts')
  const page = 'https://board.ikarus.ae'
  const calls = []
  let token = 'shown'
  globalThis.fetch = async (to, { method, body }) => (calls.push(method, body), Response.json(method === 'GET' ? { questions: [{ ...QUESTION, token }] } : { number: 7, outcome: 'stored' }))
  const board = openBoard(page)
  await board.questions()
  token = 'changed since'
  calls.length = 0
  assert.equal(await sendAnswer(page, board.answer, QUESTION, { choice: 2 }), 'stored')
  assert.deepEqual(calls, ['GET', undefined, 'POST', 'token=shown&choice=2&note='], 'the answer belongs to the question that was shown, not to a newer one')
  globalThis.fetch = async (_, { method }) => (calls.push(method), Promise.reject(new TypeError('no network')))
  calls.length = 0
  assert.equal(await sendAnswer(page, board.answer, QUESTION, {}), 'incomplete', 'an empty answer asks nobody')
  assert.deepEqual(calls, [])
  assert.equal(await sendAnswer(page, board.answer, QUESTION, { choice: 2 }), 'not-sent')
  assert.deepEqual(calls, ['GET'])
  assert.match(OUTCOME_SAYS['not-sent'], /Nothing was sent/)
  assert.equal(closesForm('not-sent'), false)
  // The board answers the list and is gone before the answer: nobody knows whether it arrived.
  globalThis.fetch = async (_, { method }) => (method === 'GET' ? Response.json({ questions: [] }) : Promise.reject(new TypeError('lost')))
  assert.equal(await sendAnswer(page, board.answer, QUESTION, { choice: 2 }), 'unclear')
  assert.match(code('ikarus/board-question.tsx'), /await sendAnswer\(page, answer, question, whole\)/)
})
test('a half answer is not thrown away without a question', skip, async () => {
  const { begun } = await open('prod')('ikarus/board-form.ts')
  for (const nothing of [{}, { choice: undefined }, { picks: [] }, { note: ' ' }]) assert.equal(begun(nothing), false, JSON.stringify(nothing))
  for (const some of [{ choice: 1 }, { picks: [2] }, { action: 'all' }, { note: 'a' }]) assert.equal(begun(some), true, JSON.stringify(some))
  assert.equal(begun({}, '', '4'), true, 'a typed number')
  const screen = code('app/ikarus/board.tsx')
  // The button, and the ways of the phone itself: a swipe or its own Back.
  assert.match(screen, /onBack=\{\(\) => \(picked === null \? router\.back\(\) : half \? setAsking\('leave'\) : askAgain\(null\)\)\}/)
  assert.match(screen, /useHoldScreen\(half, \(\) => setAsking\('leave'\)\)/)
  assert.match(screen, /const askAgain = [^}]*setHalf\(false\)/)
  assert.match(code('ikarus/board-question.tsx'), /useEffect\(\(\) => onHalf\(half\), \[half, onHalf\]\)/)
})
test('a question with pictures says what it is about', skip, async () => {
  const { explained } = await open('prod')('ikarus/board-form.ts')
  const about = { ...QUESTION, context: 'Two roofs, see the pictures.' }
  for (const shown of [about, { ...about, images: [{ position: 1 }] }, { ...about, input: { type: 'colour' } }]) assert.equal(explained(shown), true)
  for (const hidden of [QUESTION, { ...QUESTION, context: '#!opendil/v1\n<Card/>' }]) assert.equal(explained(hidden), false)
  assert.match(code('ikarus/board-question.tsx'), /\{explained\(question\) \? <ListRow title=\{question\.context\} wrapTitle \/> : null\}/)
})
test('a warning about the draft goes with the next change, one about a sent answer stays', skip, async () => {
  const { stays, OUTCOME_SAYS } = await open('prod')('ikarus/board-form.ts')
  for (const gone of ['incomplete', 'too-long', 'not-sent']) assert.equal(stays(OUTCOME_SAYS[gone]), null, gone)
  assert.equal(stays('Type both numbers. Nothing was sent.'), null)
  assert.equal(stays(OUTCOME_SAYS.unclear), OUTCOME_SAYS.unclear)
  const form = code('ikarus/board-question.tsx')
  assert.equal((form.match(/\bsetDraft\(/g) ?? []).length, 0, 'every change of the draft goes one way')
  assert.match(form, /const change = [^}]*setProblem\(stays\)/)
})
test('the address of the board can be removed', skip, async () => {
  const { dropBoard, keepBoard, keptBoard } = await open('prod')('ikarus/board.ts')
  await keepBoard('https://board.ikarus.ae')
  await dropBoard()
  assert.equal(await keptBoard(), null)
  const screen = code('app/ikarus/board.tsx')
  assert.match(screen, /title="Remove this board" onPress=\{\(\) => setAsking\('remove'\)\}/)
})
test('a tap on a notice opens the question with its number, and nothing when no open question has it', skip, async () => {
  const went = (globalThis.went = [])
  const load = release('prod', {
    '@react-native-async-storage/async-storage': 'export default { getItem: async (key) => store.get(key) ?? null }',
    'expo-router': 'export const router = { push: (to) => void went.push(to) }',
    'lucide-react-native': 'export const ListChecks = null'
  })
  const { isQuestionNotice } = await load('ikarus/question-notice.ts')
  const { askedQuestion, boardRow } = await load('ikarus/board-row.ts')
  const key = 'aB3-_'.repeat(9).slice(0, 43)
  // As the system hands a notice over that came through a gateway.
  const notice = (notificationId, identifier = 'by-the-system') => ({ identifier, content: { data: null }, trigger: { type: 'push', payload: { aps: {}, orca: { hostFingerprint: 'f', source: 'plugin', notificationId } } } })
  const settled = () => new Promise((resolve) => setTimeout(resolve, 20))
  const calls = []
  let open = [{ ...QUESTION, token: 's' }, { ...QUESTION, number: 12, title: 'Which roof?', token: 't' }]
  const answers = async (to, { method }) => (calls.push([method, to]), Response.json({ questions: open }))
  const list = () => ({ state: 'ready', questions: open })
  const tap = async (...id) => {
    went.length = calls.length = 0
    const ours = isQuestionNotice(notice(...id))
    await settled()
    return ours
  }
  globalThis.fetch = answers
  store.set('ikarus:board', 'https://board.ikarus.ae')

  assert.equal(await tap(`ikarus-question:12:${key}`), true)
  assert.deepEqual(went, ['/ikarus/board'], 'the address carries no number')
  assert.deepEqual(calls, [['GET', 'https://board.ikarus.ae/api/questions']], 'a tap answers nothing')
  assert.equal(askedQuestion(list()).title, 'Which roof?')
  assert.equal(askedQuestion(list()), null, 'and only once')

  assert.equal(await tap(`ikarus-question:13:${key}`), true, 'it is ours, so no page of a computer opens instead')
  assert.deepEqual(went, [], 'nobody asks this any more')
  assert.equal(askedQuestion(list()), null)

  for (const bad of ['', '0', '07', '-7', '7.0', ' 7', '٧', '1234567890', '7/answer'].map((number) => `ikarus-question:${number}:${key}`).concat('ikarus-question:7', 'ikarus-question:7:short', `ikarus-question:7:${key}x`, `ikarus-question:7:${key}\n`)) {
    assert.equal(await tap(bad), true, JSON.stringify(bad))
    assert.deepEqual([...went, ...calls], [], JSON.stringify(bad))
  }
  for (const other of ['agent:7', `x-ikarus-question:7:${key}`, undefined]) {
    assert.equal(await tap(other, `ikarus-question:7:${key}`), false, `${other}: the notice goes the way of the release`)
    assert.deepEqual([...went, ...calls], [])
  }

  // Nobody knows whether the question is open: the screen says why, and opens it when the board answers again.
  globalThis.fetch = async () => Promise.reject(new TypeError('no network'))
  await tap(`ikarus-question:7:${key}`)
  assert.deepEqual(went, ['/ikarus/board'])
  assert.equal(askedQuestion({ state: 'unreachable', questions: [] }), null)
  assert.equal(askedQuestion(list()).number, 7)
  await tap(`ikarus-question:7:${key}`)
  boardRow(() => undefined).onPress()
  assert.equal(askedQuestion(list()), null, 'an old tap opens nothing when somebody comes from the settings')

  assert.match(code('app/_layout.tsx'), /const target = isQuestionNotice\(response\.notification\.request\) \? null : await getNavigationTarget\(response\.notification\)\n/)
  assert.match(code('app/ikarus/board.tsx'), /if \(current\) \{\s+setList\(read\)\s+setPicked\(askedQuestion\(read\)\)/)
})
