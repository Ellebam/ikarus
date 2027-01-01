// The list "Needs you" in a browser, with invented questions. The first test uses the real board program.
import assert from 'node:assert/strict'
import test from 'node:test'
import { operatorProxy, startBoard } from '../../host/ikarus/real-board.fixture.mjs'
import { EACH, faultsOf, inLanes, load, openPages, picture } from './open-page.mjs'

const { APP_SENDER, openBoard } = await load('main/ikarus/board.ts')
const DOOR = 'ikarus/door/Door:app'
const question = (number, title, more = {}) => ({ number, title, context: '', recommendation: '', options: ['Blue', 'Green'], input: { type: 'single' }, table: null, actions: null, approve_all: false, images: [], ...more })
const MANY = [
  question(12, 'Suggestion: Use fewer colours in the calendar'),
  question(9, 'Which day is best for the new version of the calendar with its larger change of the reminders?', { plot: 'calendar' }),
  question(3, `Should \`${'long-name-'.repeat(9)}.json\` move?`, { plot: 'garden' })
]
const titles = (page, part) => page.getByRole('region', { name: part, exact: true }).getByRole('listitem').evaluateAll((all) => all.map((one) => one.querySelector('span').textContent))
const SUGGESTIONS = 'Suggestions, nobody waits for these'

test('the list', { timeout: 600_000 }, async (t) => {
  const show = await openPages(t)
  const enter = (page) => page.getByRole('button', { name: 'Needs you' }).click()
  const row = (page, name) => page.getByRole('listitem').filter({ hasText: name }).getByRole('button')

  await t.test('a question of the real board is answered from the list and leaves it', async (t) => {
    const { call, remote } = await startBoard(t, true, {}, APP_SENDER)
    const { origin } = await operatorProxy(t, remote)
    const post = (title) => call('post', { question: { title, options: ['Blue', 'Green'] } }).number
    const idea = post('Suggestion: Paint the door')
    const [first, second] = ['Which colour first?', 'Which colour second?'].map(post)
    await show({ id: DOOR, bridge: openBoard(origin) }, async (page) => {
      await enter(page)
      await row(page, 'Which colour first?').waitFor()
      assert.deepEqual(await titles(page, 'Questions'), ['Which colour first?', 'Which colour second?'], 'the oldest stands first')
      assert.deepEqual(await titles(page, SUGGESTIONS), ['Paint the door'])
      await row(page, 'Which colour first?').click()
      await page.getByText('Green', { exact: true }).click()
      await page.getByRole('button', { name: 'Send answer' }).click()
      await page.getByRole('status').getByText('Saved.', { exact: true }).waitFor()
      await page.getByRole('button', { name: 'Back' }).click()
      await row(page, 'Which colour second?').waitFor()
      await row(page, 'Which colour first?').waitFor({ state: 'detached' })
      assert.deepEqual(await titles(page, 'Questions'), ['Which colour second?'])
      await page.getByRole('button', { name: 'Close' }).click()
      await page.getByText('The page before').waitFor()
    })
    assert.equal(call('take', { number: first }).answer.choice, 2)
    for (const number of [second, idea]) assert.ok(!call('take', { number }).answer, 'the others have no answer')
  })

  await t.test('a link shows its question and does nothing more', async () => {
    const calls = []
    let waiting = 9
    const bridge = {
      questions: () => ({ state: 'ready', questions: MANY }),
      answer: (...words) => (calls.push(words), 'stored'),
      take: () => [waiting, (waiting = null)][0]
    }
    await show({ id: DOOR, bridge }, async (page) => {
      const ring = (number) => ((waiting = number), page.evaluate(() => window.ring()))
      // The number that came before the app was ready.
      await page.getByRole('heading', { name: /^Which day is best/ }).waitFor()
      assert.ok(!(await page.getByRole('radio').evaluateAll((all) => all.some((one) => one.getAttribute('aria-checked') === 'true'))), 'nothing is chosen')
      await page.getByLabel('Your own words').fill('half a thought')
      await ring(12)
      await page.getByRole('heading', { name: /^Suggestion/ }).waitFor()
      await ring(9)
      await page.getByRole('heading', { name: /^Which day is best/ }).waitFor()
      assert.equal(await page.getByLabel('Your own words').inputValue(), 'half a thought')
      await ring(77)
      await page.getByRole('alert').getByText('Question 77 is not open any more.').waitFor()
      assert.deepEqual(calls, [])
    })
  })

  await t.test('without the board the page says why and shows no old list', async () => {
    const SAID = { refused: /does not know this app/, unreachable: /not reachable/, 'no-address': /not safe/ }
    for (const [state, text] of Object.entries(SAID)) {
      let reply = { state: 'ready', questions: MANY }
      const bridge = { questions: () => reply, boardPage: () => 'https://board.example.com/' }
      await show({ id: DOOR, bridge }, async (page) => {
        await enter(page)
        await row(page, 'Which day').click()
        reply = { state, questions: [] }
        await page.getByRole('button', { name: 'Back' }).click()
        await page.getByRole('status').getByText(text).waitFor()
        assert.equal(await page.getByRole('listitem').count(), 0)
        if (state === 'refused') {
          await page.getByRole('link', { name: 'Open the board page' }).waitFor()
          assert.equal(await page.getByRole('link').getAttribute('href'), 'https://board.example.com/')
        } else assert.equal(await page.getByRole('link').count(), 0)
      })
    }
  })

  await t.test('nothing is cut off at 390 and 1440, in light and dark', () =>
    inLanes(EACH.flatMap((size) => [['full', 'ready', MANY], ['empty', 'ready', []], ['refused', 'refused', []]].map((one) => ({ ...size, one }))), ({ theme, width, one: [name, state, questions] }) =>
      show({ id: DOOR, theme, width, bridge: { questions: () => ({ state, questions }), boardPage: () => 'https://board.example.com/' } }, async (page) => {
        await enter(page)
        await page.getByRole('heading', { name: 'Needs you' }).waitFor()
        await page.getByText('Loading').waitFor({ state: 'detached' })
        if (state === 'refused') await page.getByRole('link').waitFor()
        await picture(page, `needs-you-${name}-${width}-${theme}`)
        assert.deepEqual(await faultsOf(page), [], `${name}, ${width}, ${theme}`)
      })
    ))
})
