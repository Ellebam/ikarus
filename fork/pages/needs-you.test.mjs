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
      await page.waitForTimeout(700)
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

  const ASKS = [question(1, 'Which colour?'), ...[2, 3, 4, 5, 6, 7].map((n) => question(n, `Approve number ${n}?`, { options: [], context: 'One line.\n\n'.repeat(n), actions: [{ kind: 'review', target: { task: 'one' }, command: 'do it' }] }))]
  const asked = (work, asks = ASKS) => {
    const sent = []
    let waiting = null
    const bridge = {
      // After an answer the board takes its time for the next list.
      questions: () => (sent.length ? new Promise(() => {}) : { state: 'ready', questions: asks }),
      answer: (...words) => (sent.push(words), 'stored'),
      take: () => [waiting, (waiting = null)][0]
    }
    return show({ id: DOOR, bridge, alone: (page) => page.clock.install() }, async (page) => {
      await enter(page)
      await work(page, sent, (number) => ((waiting = number), page.evaluate(() => window.ring())))
    })
  }
  const title = (page, name) => page.getByRole('heading', { level: 1, name, exact: true }).waitFor()
  const middle = async (one) => {
    const { x, y, width, height } = await one.boundingBox()
    return [x + width / 2, y + height / 2]
  }
  // The clock of the page stands still before a run begins, so a slow machine puts no longer pause between two presses.
  const stop = async (page) => page.clock.pauseAt((await page.evaluate(() => Date.now())) + 20)
  const goOn = async (page, press, gap = 150) => {
    for (let i = 0; i < 8; i++) {
      await press()
      await page.clock.runFor(gap)
    }
  }
  const has = (page) => page.evaluate(() => `${document.activeElement.tagName} ${document.activeElement.getAttribute('role') ?? ''} ${document.activeElement.textContent}`)

  await t.test('whoever goes on clicking answers, opens and approves nothing else', () =>
    asked(async (page, sent, ring) => {
      const approve = page.getByRole('button', { name: 'Approve 1' })
      await row(page, 'Which colour?').click()
      await page.getByText('Green', { exact: true }).click()
      const send = page.getByRole('button', { name: 'Send answer' })
      await send.click({ trial: true })
      const spot = await middle(send)
      await stop(page)
      for (const gap of [150, 900]) await goOn(page, () => page.mouse.click(...spot), gap)
      await page.getByRole('status').getByText('Saved.', { exact: true }).waitFor()
      await title(page, 'Which colour?')
      assert.equal(sent.length, 1)
      // Back leads to the list, and the rows there lie still as long as the clicks go on.
      await page.getByRole('button', { name: 'Back', exact: true }).click()
      await title(page, 'Needs you')
      const place = await middle(row(page, 'number 4'))
      await goOn(page, () => page.mouse.click(...place))
      // Nor does a press that began too early and ends later.
      await page.mouse.down()
      await page.clock.runFor(700)
      await page.mouse.up()
      await page.clock.runFor(700)
      await title(page, 'Needs you')
      await row(page, 'number 4').click()
      await approve.waitFor()
      const there = await middle(approve)
      await goOn(page, () => page.mouse.click(...there))
      assert.equal(sent.length, 1, 'an approval takes no click of a run')
      await page.clock.resume()
      await page.getByRole('button', { name: 'Back', exact: true }).click()
      // The button goes down in the list, and the approval comes up under it.
      await page.mouse.move(...there)
      await row(page, 'number 4').click({ trial: true })
      await page.mouse.move(...there)
      await page.mouse.down()
      await ring(4)
      await approve.click({ trial: true })
      await page.mouse.up()
      await page.waitForTimeout(100)
      assert.equal(sent.length, 1, 'nor one that began before it was shown')
      await approve.click()
      await page.getByRole('status').getByText('Saved.', { exact: true }).waitFor()
      assert.deepEqual(sent[1], [4, { note: '', action: 1 }], 'a click of its own counts')
    }))

  await t.test('an answer that is already chosen in the next question is not sent by clicking on', () =>
    inLanes(['Send answer', 'Back'], (start) =>
      asked(async (page, sent) => {
        const button = (name) => page.getByRole('button', { name, exact: true })
        // So many that a row lies under each button. Each but the first has its answer.
        await page.evaluate(() => {
          for (let n = 2; n <= 24; n++) localStorage.setItem(`ikarus.draft.${n}`, JSON.stringify({ title: `Question ${n}?`, draft: { choice: 2 } }))
        })
        await row(page, 'Question 2?').click()
        await button('Send answer').click({ trial: true })
        assert.equal(await page.getByRole('radio', { name: 'Green', checked: true }).count(), 1, 'the chosen answer waits there')
        await button('Back').click()
        await row(page, 'Question 1?').click()
        await page.getByText('Blue', { exact: true }).click()
        await button('Send answer').click({ trial: true })
        const sends = await middle(button('Send answer'))
        await button('Send answer').click()
        await page.getByRole('status').getByText('Saved.', { exact: true }).waitFor()
        await button('Back').click({ trial: true })
        const spot = start === 'Back' ? await middle(button('Back')) : sends
        await stop(page)
        await goOn(page, () => page.mouse.click(...spot), 220)
        assert.deepEqual(sent, [[1, { choice: 1 }]], start)
      }, Array.from({ length: 24 }, (_, n) => question(n + 1, `Question ${n + 1}?`)))))

  await t.test('the keyboard stays at its place, and a key that goes on does nothing else', () =>
    inLanes(['Enter', 'Space'].flatMap((key) => [[key, true], [key, false]]), async ([key, held]) => {
      const label = `${key} ${held ? 'held' : 'again and again'}`
      await asked(async (page, sent) => {
        const press = async () => {
          await page.keyboard.down(key)
          if (!held) await page.keyboard.up(key)
        }
        const still = async (wants) => {
          await goOn(page, press)
          if (held) await page.keyboard.up(key)
          await page.clock.resume()
          assert.match(await has(page), wants, label)
        }
        const use = async (one) => {
          await one.click({ trial: true })
          await page.keyboard.up(key)
          await one.focus()
          await stop(page)
          await page.keyboard.down(key)
          // Enter presses when it goes down and stays down here, Space presses when it comes up.
          if (!held || key === 'Space') await page.keyboard.up(key)
        }
        await use(row(page, 'number 3'))
        await title(page, 'Approve number 3?')
        await still(/^H1 .*number 3/)
        await use(page.getByRole('button', { name: 'Back', exact: true }))
        await title(page, 'Needs you')
        await still(/^LI .*number 3/)
        await use(row(page, 'Which colour?'))
        await title(page, 'Which colour?')
        await page.clock.resume()
        await page.getByText('Green', { exact: true }).click()
        await use(page.getByRole('button', { name: 'Clear choice' }))
        await page.clock.resume()
        await page.keyboard.press('Tab')
        assert.match(await has(page), /^BUTTON radio/, `${label}: the next stop is the first option`)
        await page.getByText('Green', { exact: true }).click()
        await use(page.getByRole('button', { name: 'Send answer' }))
        await still(/^P status /)
        await page.getByRole('status').getByText('Saved.', { exact: true }).waitFor()
        await stop(page)
        await still(/^P status Saved\.$/)
        await title(page, 'Which colour?')
        assert.deepEqual(sent, [[1, { choice: 2 }]], label)
        await use(page.getByRole('button', { name: 'Back', exact: true }))
        await title(page, 'Needs you')
        await still(/^H1 .*Needs you/)
        assert.equal(sent.length, 1, label)
      })
    }))

  await t.test('what comes late, other buttons and Tab press nothing either', async () => {
    const PICTURE = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="900" height="300"/>')}`
    const action = { kind: 'review', target: { task: 'one' }, command: 'do it' }
    const one = (more, work) => {
      const sent = []
      const late = {}
      const bridge = {
        questions: () => ({ state: 'ready', questions: [question(1, 'Do all this?', { options: [], actions: Array(7).fill(action), ...more })] }),
        answer: (...words) => (sent.push(words), new Promise((done) => (late.answer = done))),
        picture: () => new Promise((done) => (late.picture = done))
      }
      return show({ id: DOOR, bridge, alone: (page) => page.clock.install() }, async (page) => {
        const approve = page.getByRole('button', { name: 'Approve 1', exact: true })
        const status = page.getByRole('status')
        await enter(page)
        await row(page, 'Do all this?').click({ trial: true })
        await row(page, 'Do all this?').focus()
        await stop(page)
        await page.keyboard.down('Enter')
        await title(page, 'Do all this?')
        await work({ page, sent, late, approve, status })
      })
    }
    await inLanes([
      () => one({ images: [{ position: 1 }] }, async ({ page, sent, late, approve }) => {
        await page.clock.runFor(700)
        late.picture(PICTURE)
        await page.getByRole('img', { name: 'Picture 1' }).waitFor()
        await page.waitForFunction(() => document.querySelector('img').complete)
        await approve.scrollIntoViewIfNeeded()
        const place = await middle(approve)
        await goOn(page, () => page.mouse.click(...place))
        assert.equal(sent.length, 0, 'a picture that arrives starts the time again')
        await page.clock.resume()
        await approve.click()
        assert.equal(sent.length, 1)
      }),
      () => one({}, async ({ page, sent, late, approve, status }) => {
        await page.clock.resume()
        await approve.click({ trial: true })
        const place = await middle(approve)
        await page.mouse.click(...place)
        await status.getByText('Sending').waitFor()
        // The left button goes down now and comes up after the reply, while the right one is pressed.
        await page.mouse.down()
        late.answer('unclear')
        await status.getByText(/No clear reply/).waitFor()
        assert.deepEqual(await middle(approve), place, 'the button stays under the mouse')
        await approve.click({ trial: true })
        await page.mouse.down({ button: 'right' })
        await page.mouse.up()
        await page.mouse.up({ button: 'right' })
        await page.waitForTimeout(100)
        assert.equal(sent.length, 1, 'a press from before the reply does not count')
      }),
      () => one({}, async ({ page, sent, approve }) => {
        for (let i = 0; i < 4; i++) {
          await page.keyboard.press('Tab')
          await page.clock.runFor(150)
          await page.keyboard.press('Enter')
          await page.clock.runFor(150)
        }
        assert.match(await has(page), /^H1 .*Do all this/, 'Tab waits too')
        await page.keyboard.down('Enter')
        await page.clock.runFor(700)
        await page.keyboard.press('Tab')
        assert.match(await has(page), /^BUTTON .*Approve 1/, 'and then it goes to the first button')
        await page.keyboard.down('Enter')
        await page.waitForTimeout(100)
        assert.equal(sent.length, 0, 'a key that is still held down presses nothing')
        await page.keyboard.up('Enter')
        await page.keyboard.press('Enter')
        assert.ok(await approve.isDisabled())
        assert.equal(sent.length, 1)
      }),
      () => one({ actions: null, options: ['Blue', 'Green'], images: [{ position: 1 }] }, async ({ page, late }) => {
        await page.clock.resume()
        await page.getByText('Green', { exact: true }).click()
        late.picture(PICTURE)
        await page.getByRole('img', { name: 'Picture 1' }).waitFor()
        await page.getByRole('button', { name: 'Send answer' }).click({ trial: true })
        assert.match(await has(page), /^BUTTON radio/, 'the option has the keyboard again')
      }),
      () => one({ actions: null, context: '[A page](https://example.com/page)' }, async ({ page, late, status }) => {
        await page.evaluate(() => addEventListener('auxclick', () => (window.middle = true)))
        await page.getByRole('link', { name: 'A page' }).click({ button: 'middle' })
        assert.equal(await page.evaluate(() => window.middle), undefined, 'the middle button waits too')
        await page.clock.resume()
        await page.getByLabel('Your own words').fill('yes')
        await page.getByRole('button', { name: 'Send answer' }).click()
        await status.getByText('Sending').waitFor()
        await page.getByRole('button', { name: 'Back', exact: true }).click({ trial: true })
        await page.getByRole('button', { name: 'Back', exact: true }).focus()
        late.answer('refused')
        await status.getByText(/^Not saved/).waitFor()
        await page.waitForTimeout(100)
        assert.match(await has(page), /^P status Not saved/, 'the keyboard goes to the reply')
      })
    ], (work) => work())
  })

  await t.test('the list is where it was left', () =>
    show({ id: DOOR, bridge: { questions: () => ({ state: 'ready', questions: Array.from({ length: 40 }, (_, i) => question(i + 1, `Number ${i + 1}?`)) }) } }, async (page) => {
      await enter(page)
      await row(page, 'Number 30?').click()
      await title(page, 'Number 30?')
      await page.getByRole('button', { name: 'Back', exact: true }).click()
      await title(page, 'Needs you')
      const { y, height } = await row(page, 'Number 30?').boundingBox()
      assert.ok(y >= 0 && y + height <= 900, `the row stands at ${y}`)
    }))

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
        // The buttons of a new page sleep for 0.6 seconds, and a sleeping button hides what covers it.
        await page.waitForTimeout(700)
        await picture(page, `needs-you-${name}-${width}-${theme}`)
        assert.deepEqual(await faultsOf(page), [], `${name}, ${width}, ${theme}`)
      })
    ))
})
