// The answer screen in a browser, with invented questions. The first test sends its answers to the real board program.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import path from 'node:path'
import test from 'node:test'
import { operatorProxy, startBoard } from '../../host/ikarus/real-board.fixture.mjs'
import { EACH, faultsOf, inLanes, load, openPages, picture, tree } from './open-page.mjs'

const { APP_SENDER, openBoard } = await load('main/ikarus/board.ts')
const SCREEN = 'ikarus/questions/AnswerScreen'
const WORDS = 'Ä "quoted" & a=b + 100%\n\n  second line, <b>not bold</b> 🙂'
const press = (page, name) => page.getByRole('button', { name, exact: true }).click()
const tick = (page, name) => page.getByText(name, { exact: true }).click()
const write = (page, words = WORDS) => page.getByLabel('Your own words').fill(words)
const status = (page) => page.getByRole('status')
const keys = async (page, name, ...pressed) => {
  await page.getByRole('slider', { name }).focus()
  for (const key of pressed) await page.keyboard.press(key)
}

const OPTIONS = { options: ['Blue', 'Green', 'Red'] }
const REVIEW = { kind: 'review', target: { task: 'one', stage: 'end', used: 2 } }
const PULL = (n) => ({ kind: 'merge', target: { forge: 'github', repository: 'github.com/example/calendar', pull_request: n, branch: 'main', head: 'a'.repeat(40), base: 'b'.repeat(40) } })
// Each kind by option, by own words and by both. `wants` is what the board must hold afterwards.
const KINDS = [
  ['single by option', OPTIONS, (p) => tick(p, 'Green'), { choice: 2, option: 'Green', note: '' }],
  ['single by words', OPTIONS, (p) => write(p), { choice: null, note: WORDS }],
  ['single by both', OPTIONS, async (p) => { await tick(p, 'Red'); await write(p) }, { choice: 3, note: WORDS }],
  ['single taken back', OPTIONS, async (p) => { await tick(p, 'Red'); await press(p, 'Clear choice'); await write(p) }, { choice: null, note: WORDS }],
  ['multiple by option', { ...OPTIONS, input: { type: 'multiple' } }, async (p) => { await tick(p, 'Red'); await tick(p, 'Green'); await tick(p, 'Blue'); await tick(p, 'Green') }, { value: [1, 3], note: '' }],
  ['multiple by words', { ...OPTIONS, input: { type: 'multiple' } }, (p) => write(p), { value: null, note: WORDS }],
  ['multiple by both', { ...OPTIONS, input: { type: 'multiple' } }, async (p) => { await tick(p, 'Green'); await write(p) }, { value: [2], note: WORDS }],
  ['rank by option', { ...OPTIONS, input: { type: 'rank' } }, async (p) => { await press(p, 'Move up: Red'); await press(p, 'Move down: Blue') }, { value: [3, 1, 2], note: '' }],
  ['rank as it stands', { ...OPTIONS, input: { type: 'rank' } }, (p) => tick(p, 'Use this order'), { value: [1, 2, 3], note: '' }],
  ['rank by words', { ...OPTIONS, input: { type: 'rank' } }, (p) => write(p), { value: null, note: WORDS }],
  ['rank by both', { ...OPTIONS, input: { type: 'rank' } }, async (p) => { await press(p, 'Move up: Green'); await write(p) }, { value: [2, 1, 3], note: WORDS }],
  ['number by option', { input: { type: 'number', min: 1, max: 9 } }, (p) => keys(p, 'Value', 'ArrowRight', 'ArrowRight'), { value: 3, note: '' }],
  ['number at its start', { input: { type: 'number', min: 1, max: 9 } }, (p) => tick(p, 'Use 1'), { value: 1, note: '' }],
  ['number by words', { input: { type: 'number', min: 1, max: 9 } }, (p) => write(p), { value: null, note: WORDS }],
  ['number by both', { input: { type: 'number', min: 1, max: 9 } }, async (p) => { await keys(p, 'Value', 'End'); await write(p) }, { value: 9, note: WORDS }],
  ['range by option', { input: { type: 'range', min: 10, max: 20 } }, async (p) => { await keys(p, 'From', 'ArrowRight'); await keys(p, 'To', 'ArrowLeft', 'ArrowLeft') }, { value: [11, 18], note: '' }],
  ['range by words', { input: { type: 'range', min: 10, max: 20 } }, (p) => write(p), { value: null, note: WORDS }],
  ['range by both', { input: { type: 'range', min: 10, max: 20 } }, async (p) => { await keys(p, 'From', 'ArrowRight'); await write(p) }, { value: [11, 20], note: WORDS }],
  ['only words', {}, (p) => write(p), { choice: null, note: WORDS }],
  ['approval by button', { actions: [REVIEW] }, null, { matched: REVIEW, note: '' }, 'Approve 1'],
  ['approval by both', { actions: [REVIEW] }, (p) => write(p), { matched: REVIEW, note: WORDS }, 'Approve 1'],
  ['approval by words alone', { actions: [REVIEW] }, (p) => write(p), { matched: null, note: WORDS }, 'Send note without approval'],
  ['the second of two', { actions: [PULL(1), PULL(2)], approve_all: true }, null, { matched: [PULL(2)], note: '' }, 'Approve 2'],
  ['approve all', { actions: [PULL(1), PULL(2)], approve_all: true }, null, { matched: [PULL(1), PULL(2)], note: '' }, 'Approve all']
]

test('the answer screen', { timeout: 600_000 }, async (t) => {
  const show = await openPages(t)
  const own = (outcome, work, more = {}, width = 1440) => {
    const sent = []
    const question = { number: 7, title: 'Which colour?', context: '', recommendation: '', options: ['Blue', 'Green'], input: { type: 'single' }, table: null, actions: null, approve_all: false, images: [], ...more }
    const bridge = { questions: () => ({ state: 'ready', questions: [question] }), answer: async (...words) => (sent.push(words), outcome(sent.length)) }
    return show({ id: `${SCREEN}:live`, query: { number: '7' }, width, bridge }, (page) => work(page, sent))
  }
  const again = async (page) => {
    await page.reload({ timeout: 90_000 })
    await page.getByRole('heading', { level: 1 }).waitFor()
  }

  await t.test('each kind arrives at the real board, once and unchanged, in light and dark', async (t) => {
    const { call, remote } = await startBoard(t, true, {}, APP_SENDER)
    const { origin } = await operatorProxy(t, remote)
    const board = openBoard(origin)
    const plain = (action) => action && { kind: action.kind, target: action.target }
    await inLanes(['light', 'dark'].flatMap((theme) => KINDS.map((kind) => [theme, ...kind])), async ([theme, name, more, act, wants, button = 'Send answer']) => {
      const label = `${name}, ${theme}`
      const { number, error } = call('post', { question: { title: `Which one, ${name}?`, ...more } })
      assert.ok(number, `${label}: ${error}`)
      await show({ id: `${SCREEN}:live`, theme, query: { number: String(number) }, bridge: board }, async (page) => {
        await page.getByRole('heading', { name: `Which one, ${name}?` }).waitFor()
        await act?.(page)
        assert.equal(await status(page).textContent(), '', `${label}: nothing is said before it is sent`)
        await press(page, button)
        await status(page).getByText('Saved.', { exact: true }).waitFor()
      })
      const { answer } = call('take', { number, expect: more.approve_all ? more.actions : more.actions?.[0] })
      assert.equal(answer.source, more.actions ? undefined : 'mac', label)
      for (const [part, want] of Object.entries(wants)) {
        const got = part !== 'matched' ? answer[part] : Array.isArray(answer.matched) ? answer.matched.map(plain) : plain(answer.matched)
        assert.deepEqual(got, want, `${label}: ${part}`)
      }
    })
  })

  await t.test('only the word of the board makes it saved, and the text stays until then', async () => {
    const source = readFileSync(path.join(tree, 'src/shared/ikarus/board-answer.ts'), 'utf8')
    const outcomes = source.match(/type BoardOutcome = (.*)/)[1].match(/[a-z-]+(?=')/g)
    assert.ok(outcomes.length >= 9)
    await inLanes([...outcomes.filter((one) => one !== 'stored'), 'throws'], async (outcome) => {
      const replies = (time) => {
        if (time === 1 && outcome === 'throws') throw new Error('lost')
        return time === 1 ? outcome : 'stored'
      }
      await own(replies, async (page, sent) => {
        await tick(page, 'Green')
        await write(page)
        await press(page, 'Send answer')
        await status(page).filter({ hasText: /\w/, hasNotText: 'Sending' }).waitFor()
        assert.doesNotMatch(await status(page).textContent(), /^Saved/, outcome)
        assert.equal(sent.length, 1, `${outcome}: nothing is sent again by itself`)
        await again(page)
        assert.equal(await page.getByLabel('Your own words').inputValue(), WORDS, outcome)
        assert.ok(await page.getByRole('radio', { name: 'Green' }).isChecked(), outcome)
        await press(page, 'Send answer')
        await status(page).getByText('Saved.', { exact: true }).waitFor()
        assert.deepEqual(sent[1], [7, { choice: 2, note: WORDS }], outcome)
        assert.deepEqual(await page.evaluate(() => Object.keys(localStorage).filter((key) => key.startsWith('ikarus.'))), [], `${outcome}: nothing stays after it was saved`)
      })
    })
  })

  await t.test('a click for the page before, Enter and a double click do no harm', () =>
    own(() => new Promise((done) => setTimeout(done, 300, 'taken')), async (page, sent) => {
      await page.evaluate(() => localStorage.setItem('ikarus.draft.7', JSON.stringify({ title: 'Which colour?', draft: { choice: 1 } })))
      // Notes the state of the button in the moment when it comes up.
      await page.evaluate(() => {
        window.first = new Promise((done) => {
          new MutationObserver(() => {
            const button = [...document.querySelectorAll('button')].find((one) => one.textContent === 'Send answer')
            if (button) done(button.disabled)
          }).observe(document.body, { childList: true, subtree: true })
        })
        return window.__orcaComponentFixtureHost.render(new URLSearchParams(location.search).get('id'), 'light')
      })
      assert.equal(await page.evaluate(() => window.first), true, 'the button waits a moment after the page came up')
      assert.ok(await page.getByRole('radio', { name: 'Blue' }).isChecked())
      await page.getByLabel('Your own words').press('Enter')
      await page.getByRole('radio', { name: 'Blue' }).press('Enter')
      assert.equal(sent.length, 0)
      await page.getByRole('button', { name: 'Send answer' }).dblclick()
      await status(page).getByText(/already/).waitFor()
      assert.equal(sent.length, 1)
    }))

  await t.test('an answer on its way is still shown after leaving the question', async () => {
    for (const [said, text] of [['stored', /^Saved\.$/], ['refused', /does not know this app/]]) {
      let arrive
      await own(() => new Promise((done) => { arrive = () => done(said) }), async (page, sent) => {
        await tick(page, 'Green')
        await press(page, 'Send answer')
        await status(page).getByText('Sending').waitFor()
        await press(page, 'Back')
        await page.getByText('No question').waitFor()
        await page.evaluate(() => window.__orcaComponentFixtureHost.render(new URLSearchParams(location.search).get('id'), 'light'))
        await page.getByRole('heading', { level: 1 }).waitFor()
        await page.waitForTimeout(700)
        assert.equal(await status(page).textContent(), 'Sending', said)
        assert.ok(await page.getByRole('button', { name: 'Send answer' }).isDisabled(), said)
        arrive()
        await status(page).filter({ hasText: text }).waitFor()
        assert.equal(sent.length, 1)
      })
    }
  })

  await t.test('an approval shows its result in sight and names what was approved', () =>
    inLanes([390, 1440].flatMap((width) => ['stored', 'refused'].map((said) => [width, said])), ([width, said]) =>
      own(() => said, async (page) => {
        await press(page, 'Approve 1')
        await status(page).filter({ hasText: said === 'stored' ? /^Saved\.$/ : /^Not saved/ }).waitFor()
        await page.waitForTimeout(300)
        const { y, height } = await status(page).boundingBox()
        assert.ok(y >= 0 && y + height <= 900, `${said} at ${width} stands from ${y}`)
        const names = await page.getByRole('button', { name: /^Approve/ }).allTextContents()
        assert.deepEqual(names, [said === 'stored' ? 'Approved 1' : 'Approve 1', 'Approve 2', 'Approve all'])
      }, { options: [], context: 'One line.\n\n'.repeat(12), actions: [1, 2].map((n) => ({ ...PULL(n), text: '', command: `gh pr merge ${n}` })), approve_all: true }, width)))

  await t.test('a setting that is switched off and on again is the same one', async () => {
    const use = (page) => page.getByRole('checkbox').click()
    await own(() => 'stored', async (page, sent) => {
      await press(page, 'Move up: Green')
      await use(page)
      await use(page)
      await press(page, 'Send answer')
      await status(page).getByText('Saved.').waitFor()
      assert.deepEqual(sent, [[7, { picks: [2, 1] }]])
    }, { input: { type: 'rank' } })
    for (const [type, keep] of [['number', { value: 3 }], ['range', { from: 3, to: 9 }]]) {
      await own(() => 'stored', async (page, sent) => {
        await keys(page, type === 'number' ? 'Value' : 'From', 'ArrowRight', 'ArrowRight')
        await use(page)
        await page.getByText('Nothing chosen yet').waitFor()
        await use(page)
        await press(page, 'Send answer')
        await status(page).getByText('Saved.').waitFor()
        // An empty field does not travel.
        assert.deepEqual(JSON.parse(JSON.stringify(sent)), [[7, keep]])
      }, { options: [], input: { type, min: 1, max: 9 } })
    }
  })

  await t.test('the text of an agent is drawn, loads nothing and hides nothing', () =>
    show({ id: `${SCREEN}:marks` }, async (page) => {
      const asked = []
      page.on('request', (request) => asked.push(request.url()))
      const main = page.getByRole('article')
      await main.getByText('What happens', { exact: true }).waitFor()
      assert.equal(await main.locator('strong', { hasText: 'weight' }).count(), 1)
      assert.equal(await page.getByRole('heading', { level: 1 }).locator('code').textContent(), 'calendar.json')
      assert.equal(await main.getByRole('listitem').filter({ hasText: /^(one|two)$/ }).count(), 2)
      assert.equal(await main.getByRole('cell', { name: 'All' }).locator('strong').count(), 1)
      const links = await main.getByRole('link').evaluateAll((all) => all.map((one) => [one.textContent, one.getAttribute('href'), one.title, one.target]))
      assert.deepEqual(links, [['A page', 'https://example.com/page'], ['https://example.com/why', 'https://example.com/why']].map(([text, to]) => [text, to, to, '_blank']))
      const text = await main.innerText()
      for (const written of ['[another one](http://example.com/plain)', '[a bad one](javascript:alert(1))', '![A picture](https://example.com/picture.png)', '<b>tags</b>', '<!-- a hidden remark -->', '[named]: https://example.com/hidden', '1. Keep it, see [the page](https://example.com/keep)']) {
        assert.ok(text.includes(written), `${written} stands there`)
      }
      assert.match(text, /First line\n+second line/)
      assert.equal(await main.locator('img').count(), 0)
      assert.deepEqual(asked.filter((url) => url.includes('example.com')), [])
    }))

  await t.test('a tag for a program stands there as it was written', () =>
    own(() => 'stored', async (page) => {
      const text = await page.getByRole('article').innerText()
      for (const written of ['<script>one()</script>', 'In a line <script>two()</script> too', '<b title="&lt;">']) assert.ok(text.includes(written), `${written} in ${text}`)
    }, { context: '<script>one()</script>\n\nIn a line <script>two()</script> too\n\n> <b title="&lt;">' }))

  await t.test('the draft of one question never moves to another one', () =>
    show({ id: `${SCREEN}:pair` }, async (page) => {
      const title = (name) => page.getByRole('heading', { name }).waitFor()
      await title('The first question?')
      await write(page, 'for the first')
      await press(page, 'Other question')
      await title('The second question?')
      assert.equal(await page.getByLabel('Your own words').inputValue(), '')
      await write(page, 'for the second')
      await press(page, 'Other question')
      await title('The first question?')
      assert.equal(await page.getByLabel('Your own words').inputValue(), 'for the first')
      await press(page, 'Send answer')
      await status(page).getByText('Saved.', { exact: true }).waitFor()
      await press(page, 'Other question')
      await title('The second question?')
      assert.equal(await status(page).textContent(), '', 'nor does the reply')
      assert.equal(await page.getByLabel('Your own words').inputValue(), 'for the second')
    }))

  await t.test('after an unclear reply an answer that is there already may be the first one', () =>
    inLanes([['taken', /already has an answer.*may be the one you sent before/], ['gone', /is gone.*sent before may have arrived/]], ([said, text]) => own((time) => (time === 1 ? 'unclear' : said), async (page) => {
      await tick(page, 'Green')
      await press(page, 'Send answer')
      await status(page).getByText(/No clear reply/).waitFor()
      await press(page, 'Send answer')
      await status(page).getByText(text).waitFor()
      assert.doesNotMatch(await status(page).textContent(), /Not saved/)
    }, { title: `Which colour, ${said}?` })))

  await t.test('a text that is too long says so before it is sent', () =>
    own(() => 'stored', async (page, sent) => {
      await write(page, 'a'.repeat(5000))
      await status(page).getByText(/longer than the board takes/).waitFor()
      // Close to the limit too, before the app adds what the board wants to know besides.
      await write(page, 'ä'.repeat(2728))
      await status(page).getByText(/longer than the board takes/).waitFor()
      await write(page, 'short')
      await status(page).filter({ hasNotText: /\w/ }).waitFor({ state: 'attached' })
      await press(page, 'Send answer')
      await status(page).getByText('Saved.', { exact: true }).waitFor()
      assert.equal(sent.length, 1)
    }))

  await t.test('nor is an approval sent with a text that is too long', () =>
    own(() => 'stored', async (page) => {
      const approve = page.getByRole('button', { name: 'Approve 1' })
      await approve.click({ trial: true })
      await write(page, 'ä'.repeat(2728))
      await status(page).getByText(/longer than the board takes/).waitFor()
      assert.ok(await approve.isDisabled())
    }, { options: [], actions: [{ ...REVIEW, command: 'do it' }] }))

  await t.test('nobody answers before each picture was seen, and a document leads to the board page', async () => {
    const question = { number: 7, title: 'Which colour?', context: '', recommendation: '', options: ['Blue', 'Green'], input: { type: 'single' }, table: null, actions: null, approve_all: false, images: [{ position: 1 }, { position: 2 }] }
    const dot = (colour) => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="90"><rect width="1400" height="90" fill="${colour}"/></svg>`)}`
    const asked = []
    let second = null
    const bridge = { questions: () => ({ state: 'ready', questions: [question] }), answer: () => 'stored', picture: (...words) => (asked.push(words.join()), words[1] === 1 ? dot('red') : second), boardPage: () => 'https://board.example.com/' }
    await show({ id: `${SCREEN}:live`, query: { number: '7' }, width: 390, bridge }, async (page) => {
      const send = page.getByRole('button', { name: 'Send answer' })
      await tick(page, 'Green')
      await page.getByRole('img', { name: 'Picture 1' }).waitFor()
      await page.getByRole('alert').getByText('Picture 2 did not load.').waitFor()
      await page.waitForTimeout(700)
      assert.ok(await send.isDisabled(), 'one picture is missing')
      second = 'data:image/png;base64,AAAA'
      await press(page, 'Try again')
      await page.getByRole('alert').waitFor()
      assert.ok(await send.isDisabled(), 'a picture that cannot be drawn was not seen')
      second = dot('blue')
      await press(page, 'Try again')
      await page.getByRole('img', { name: 'Picture 2' }).waitFor()
      const width = () => page.getByRole('img', { name: 'Picture 1' }).evaluate((one) => one.getBoundingClientRect().width)
      assert.ok((await width()) < 390)
      await press(page, 'Picture 1, show in full size')
      assert.equal(await width(), 1400)
      assert.deepEqual(asked.sort(), ['7,1', '7,2', '7,2', '7,2'])
      await send.click()
      await status(page).getByText('Saved.').waitFor()
    })
    Object.assign(question, { images: [], context: '#!opendil/v1\n<Text>One</Text>' })
    await show({ id: `${SCREEN}:live`, query: { number: '7' }, bridge }, async (page) => {
      assert.equal(await page.getByRole('link', { name: 'Open the board page' }).getAttribute('href'), 'https://board.example.com/')
      assert.equal(await page.getByRole('button', { name: 'Send answer' }).count(), 0)
    })
  })

  await t.test('nothing is cut off at 390 and 1440, in light and dark', async () => {
    const source = readFileSync(path.join(tree, `src/renderer/src/${SCREEN}.fixture.tsx`), 'utf8')
    const names = [...source.matchAll(/^export const (\w+)/gm)].map(([, name]) => name).filter((name) => !['live', 'pair'].includes(name))
    assert.ok(names.length >= 9)
    await inLanes(EACH.flatMap((size) => names.map((name) => ({ name, ...size }))), ({ name, theme, width }) =>
      show({ id: `${SCREEN}:${name}`, theme, width }, async (page) => {
        // The buttons of a new page sleep for 0.6 seconds, and a sleeping button hides what covers it.
        await page.waitForTimeout(700)
        await picture(page, `answer-${name}-${width}-${theme}`)
        assert.deepEqual(await faultsOf(page), [], `${name}, ${width}, ${theme}`)
      })
    )
  })
})
