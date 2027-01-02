// The list "Needs you" in a browser, with invented questions. The first test uses the real board program.
import assert from 'node:assert/strict'
import test from 'node:test'
import { operatorProxy, startBoard } from '../../host/ikarus/real-board.fixture.mjs'
import { EACH, faultsOf, inLanes, load, openPages, picture } from './open-page.mjs'

const { APP_SENDER, openBoard } = await load('main/ikarus/board.ts')
const DOOR = 'ikarus/door/Door:app'
const WAITING = 'ikarus/door/Door:waiting'
const question = (number, title, more = {}) => ({ number, title, context: '', recommendation: '', options: ['Blue', 'Green'], input: { type: 'single' }, table: null, actions: null, approve_all: false, images: [], ...more })
const MANY = [
  question(12, 'Suggestion: Use fewer colours in the calendar'),
  question(9, 'Which day is best for the new version of the calendar with its larger change of the reminders?', { plot: 'calendar' }),
  question(3, `Should \`${'long-name-'.repeat(9)}.json\` move?`, { plot: 'garden' })
]
const titles = (page, part) => page.getByRole('region', { name: part, exact: true }).getByRole('listitem').evaluateAll((all) => all.map((one) => one.querySelector('span').textContent))
const SUGGESTIONS = 'Suggestions, nobody waits for these'

test('the list', { timeout: 600_000 }, async (t) => {
  const show = await openPages(t, '/src/ikarus/door/PageContent.tsx')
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

  await t.test('a link to a brand new question waits for a new list before it says anything', async () => {
    let waiting = null
    let fresh
    const lists = [MANY, new Promise((resolve) => (fresh = resolve))]
    let asked = 0
    const bridge = {
      questions: async () => ({ state: 'ready', questions: await lists[Math.min(asked++, 1)] }),
      take: () => [waiting, (waiting = null)][0]
    }
    await show({ id: DOOR, bridge }, async (page) => {
      await enter(page)
      await row(page, 'Which day').waitFor()
      waiting = 20
      await page.evaluate(() => window.ring())
      for (const end = Date.now() + 5000; asked < 2; ) {
        assert.ok(Date.now() < end, 'the list is loaded again at once')
        await page.waitForTimeout(20)
      }
      assert.equal(await page.getByRole('alert').count(), 0, 'nothing is said from the old list')
      fresh([...MANY, question(20, 'Is this one new?')])
      await page.getByRole('heading', { name: 'Is this one new?' }).waitFor()
    })
  })

  await t.test('agents, a worker at a permission, bots and people stand there, and a silent computer is named', () =>
    show({ id: WAITING, bridge: { questions: () => ({ state: 'ready', questions: MANY }) } }, async (page) => {
      await enter(page)
      const part = page.getByRole('region', { name: 'Agents and bots', exact: true })
      await part.getByRole('listitem').nth(4).waitFor()
      const rows = await part.getByRole('listitem').allInnerTexts()
      // The one that waits longest stands first. An agent that works or is done is not there.
      for (const [place, words] of ['Plant the beans', /Garden bot[^]*Robin/, 'Water the herbs', /Garden bot[^]*Order new pots/, 'Repair the fence'].entries()) assert.match(rows[place], new RegExp(words), rows.join(' | '))
      assert.equal(rows.length, 5, rows.join(' | '))
      await page.getByText('No word from Shed computer.').waitFor()
      await page.getByRole('region', { name: 'Questions' }).waitFor()
      assert.deepEqual(await page.getByRole('main').getByRole('region').evaluateAll((all) => all.map((one) => one.getAttribute('aria-label'))), ['Questions', 'Agents and bots', SUGGESTIONS])
      // The app hears of it by itself: one goes on, and one that worked comes to a permission.
      await page.evaluate(async () => {
        const { useAppStore } = await import('/src/store/index.ts')
        const tell = (place, state, prompt) => useAppStore.getState().setAgentStatus(`tab-${place}:${String(place).repeat(8)}-1111-4111-8111-111111111111`, { state, prompt, agentType: 'claude' })
        tell(1, 'working', 'Plant the beans')
        tell(3, 'waiting', 'Count the seeds')
      })
      await part.getByRole('listitem').filter({ hasText: 'Count the seeds' }).waitFor()
      await part.getByRole('listitem').filter({ hasText: 'Plant the beans' }).waitFor({ state: 'detached' })
      assert.equal(await part.getByRole('listitem').count(), 5)
      // The row leads to the agent, and the list makes room for it.
      await part.getByRole('listitem').filter({ hasText: 'Water the herbs' }).click()
      await page.getByText('The page before').waitFor()
      assert.match(await page.evaluate(async () => (await import('/src/store/index.ts')).useAppStore.getState().activeTabId), /^tab-2/)
    }))

  await t.test('two pages that load at the same time miss no part', async () => {
    const lost = []
    const watch = (page) => {
      page.on('requestfailed', (request) => lost.push(request.url()))
      page.on('response', (response) => response.status() >= 400 && lost.push(`${response.status()} ${response.url()}`))
    }
    await Promise.all([390, 1440].map((width) =>
      show({ id: WAITING, width, alone: watch, bridge: { questions: () => ({ state: 'ready', questions: MANY }) } }, async (page) => {
        await enter(page)
        await row(page, 'Which day').waitFor()
        await page.getByText('Order new pots').waitFor()
        assert.equal(await page.getByRole('listitem').count(), 8)
      })))
    assert.deepEqual(lost, [])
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
        assert.deepEqual(await page.getByRole('listitem').allInnerTexts(), [])
        if (state === 'refused') {
          await page.getByRole('link', { name: 'Open the board page' }).waitFor()
          assert.equal(await page.getByRole('link').getAttribute('href'), 'https://board.example.com/')
        } else assert.equal(await page.getByRole('link').count(), 0)
      })
    }
  })

  await t.test('nothing is cut off at 390 and 1440, in light and dark', () =>
    inLanes(EACH.flatMap((size) => [['waiting', 'ready', MANY, WAITING], ['full', 'ready', MANY], ['empty', 'ready', []], ['refused', 'refused', []]].map((one) => ({ ...size, one }))), ({ theme, width, one: [name, state, questions, id = DOOR] }) =>
      show({ id, theme, width, bridge: { questions: () => ({ state, questions }), boardPage: () => 'https://board.example.com/' } }, async (page) => {
        await enter(page)
        await page.getByRole('heading', { name: 'Needs you' }).waitFor()
        await page.getByText('Loading').waitFor({ state: 'detached' })
        if (state === 'refused') await page.getByRole('link').waitFor()
        if (id === WAITING) await page.getByText('Order new pots').waitFor()
        await picture(page, `needs-you-${name}-${width}-${theme}`)
        assert.deepEqual(await faultsOf(page), [], `${name}, ${width}, ${theme}`)
      })
    ))
})
