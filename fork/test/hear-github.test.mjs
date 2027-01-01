// The silent look at GitHub with made-up news: node --test fork/test/hear-github.test.mjs
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import fs, { readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import test from 'node:test'
import { pathToFileURL } from 'node:url'

/** Says yes to each form, for the packages of Orca that are not installed here. */
const ANY_FORM = `data:text/javascript,${encodeURIComponent(`export const z = new Proxy(() => z, { get: (_, name) => (name === Symbol.toPrimitive ? () => "" : z), apply: () => z }); export { ${'EpochMsSchema OpaqueIdSchema SequenceSchema string number boolean object strictObject looseObject array record union discriminatedUnion literal enum unknown custom tuple lazy preprocess any never null'.split(' ').map((one) => `z as ${one}`).join()} }`)}`

/** What the binding takes from the app: the program gh and the data folder. */
const PARTS_OF_THE_APP = `data:text/javascript,${encodeURIComponent('export const ghExecFileAsync = (...all) => globalThis.madeUpGh(...all); export const getDataFile = () => globalThis.madeUpFolder + "/orca-data.json"')}`
registerHooks({
  resolve: (name, context, next) => {
    if (!context.parentURL?.endsWith('.ts')) return next(name, context)
    if (context.parentURL.includes('/fork/own/') && name.startsWith('../')) return next(PARTS_OF_THE_APP, context)
    if (name === 'zod' || name.startsWith('@')) return next(ANY_FORM, context)
    return next(name.startsWith('.') ? `${name.replace(/\.js$/, '')}.ts` : name, context)
  },
  load: (url, context, next) =>
    url.endsWith('.ts') ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) } : next(url, context)
})
const { HearGitHub, EMPTY_STATE } = await import('../own/src/main/ikarus/hear-github.ts')
const { GitHubQuestions } = await import('../own/src/main/ikarus/ask-github.ts')

const MINUTE = 60_000
const START = Date.UTC(2027, 0, 1, 12)
const OWNER = { id: 1, login: 'owner', type: 'User' }
const GUEST = { id: 2, login: 'guest', type: 'User' }
const ROBOT = { id: 3, login: 'robot[bot]', type: 'Bot' }
const iso = (at) => new Date(at).toISOString()

/** A GitHub with one project, number 77, that answers as the program gh prints it. */
function gitHub() {
  const all = { issues: [], 'issues/comments': [], pulls: [], 'pulls/comments': [] }
  const web = 'https://github.com/acme/tool'
  const world = { all, calls: [], down: false, name: 'acme/tool', id: 1000 }
  const next = () => (world.id += 1)
  world.issue = (at, more = {}) => {
    const id = next()
    const one = { id, number: id, title: 'A title', body: 'A body', user: GUEST, created_at: iso(at), updated_at: iso(at), html_url: `${web}/issues/${id}`, ...more }
    all.issues.push(one)
    return one
  }
  world.pull = (at, more = {}) => {
    const one = world.issue(at, { pull_request: {}, ...more })
    one.html_url = `${web}/pull/${one.number}`
    all.pulls.push({ ...one, id: one.id + 500_000, merged_at: null })
    return all.pulls.at(-1)
  }
  world.merge = (pull, at, by = OWNER) => Object.assign(pull, { merged_at: iso(at), updated_at: iso(at), merged_by: by })
  world.comment = (at, more = {}) => {
    const id = next()
    const one = { id, body: 'Please look', user: GUEST, created_at: iso(at), updated_at: iso(at), html_url: `${web}/issues/5#issuecomment-${id}`, issue_url: 'https://api.github.com/repos/acme/tool/issues/5', ...more }
    all['issues/comments'].push(one)
    return one
  }
  world.codeComment = (at, more = {}) => {
    const id = next()
    const one = { id, body: 'In this line', user: GUEST, created_at: iso(at), updated_at: iso(at), html_url: `${web}/pull/6#discussion_r${id}`, pull_request_url: 'https://api.github.com/repos/acme/tool/pulls/6', ...more }
    all['pulls/comments'].push(one)
    return one
  }
  world.answer = (asked) => {
    const path = asked.replace(/^(repos\/acme\/tool|repositories\/77)(?=\/|$)/i, 'project')
    if (path === 'user') return OWNER
    if (path === 'project') return { id: 77, full_name: world.name }
    const pull = /^project\/pulls\/(\d+)$/.exec(path)
    if (pull) return all.pulls.find((one) => one.number === Number(pull[1]))
    const [, list, words] = /^project\/([\w/]+)\?(.*)$/.exec(path) ?? []
    if (!all[list]) return null
    const query = new URLSearchParams(words)
    const by = `${query.get('sort')}_at`
    assert.equal(query.get('direction'), 'desc')
    const size = Number(query.get('per_page'))
    const from = (Number(query.get('page') ?? 1) - 1) * size
    return [...all[list]].sort((a, b) => b[by].localeCompare(a[by])).slice(from, from + size).map(({ merged_by: _, ...one }) => one)
  }
  world.run = async (words) => {
    world.calls.push(words)
    assert.deepEqual(words.slice(0, 4), ['api', '--method', 'GET', '--include'])
    if (world.down) throw Object.assign(new Error('no network'), { stdout: '', stderr: 'error connecting to api.github.com' })
    const body = JSON.stringify(world.answer(words[4]))
    if (body === 'null') throw Object.assign(new Error('gone'), { stdout: 'HTTP/2.0 404 Not Found\r\n\r\n{}', stderr: 'gh: Not Found (HTTP 404)' })
    const tag = `W/"${createHash('sha256').update(body).digest('hex')}"`
    if (words[6] === `If-None-Match: ${tag}`) throw Object.assign(new Error('exit 1'), { stdout: `HTTP/2.0 304 Not Modified\r\nEtag: ${tag}\r\n\r\n`, stderr: 'gh: HTTP 304' })
    return `HTTP/2.0 200 OK\r\nEtag: ${tag}\r\n\r\n${body}`
  }
  return world
}

/** Orca makes the id of a rule from what it says, so a changed rule has a new one. With the release here its own code does it. */
const spec = process.env.IKARUS_TREE && (await import(pathToFileURL(path.join(process.env.IKARUS_TREE, 'src/cli/automations/automation-event-trigger-spec.ts')).href))
const idOf = (one) =>
  spec ? spec.parseAutomationEventTrigger(spec.formatAutomationEventTrigger(one)).id : `on-${createHash('sha256').update(JSON.stringify(one)).digest('hex').slice(0, 16)}`
const rule = (event, { id, ...more } = {}) => {
  const one = { source: 'github', event, in: ['github:900:77'], ...more }
  return { id: id ?? idOf(one), ...one }
}
const automation = (on, more = {}) => ({ id: `a-${on[0].event}`, name: 'One', enabled: true, bot: { botId: 'b' }, on, missedRunGraceMinutes: 720, createdAt: START - MINUTE, updatedAt: START - MINUTE, ...more })

function look(automations, world = gitHub()) {
  const seen = { rows: [], now: START, state: structuredClone(EMPTY_STATE), world, automations }
  const make = () => {
    seen.questions = new GitHubQuestions(world.run)
    seen.ear = new HearGitHub({
      automations: () => seen.automations,
      ask: (path) => seen.questions.ask(path),
      readState: () => structuredClone(seen.state),
      writeState: (state) => (seen.state = structuredClone(state)),
      note: (row) => seen.rows.push(row),
      now: () => seen.now
    })
  }
  make()
  seen.restart = make
  seen.look = async (after = MINUTE) => {
    seen.now += after
    await seen.ear.look()
  }
  seen.starts = () => seen.rows.filter((row) => row.outcome === 'would start')
  return seen
}
const says = (seen) => seen.rows.map((row) => `${row.kind} ${row.outcome}${row.reason ? `: ${row.reason}` : ''}`)

const KINDS = {
  issue_opened: (world, at) => world.issue(at),
  pr_opened: (world, at) => world.pull(at),
  comment: (world, at) => world.comment(at),
  review_comment: (world, at) => world.codeComment(at),
  pr_merged: (world, at) => world.merge(world.pull(at - MINUTE), at)
}
for (const [kind, happen] of Object.entries(KINDS)) {
  test(`${kind}: once, also when it is changed, stands there twice, or comes while Ikarus is off`, async () => {
    const seen = look([automation([rule(kind)])])
    happen(seen.world, START - 5 * MINUTE)
    await seen.look()
    assert.deepEqual(seen.rows, [], 'older than the rule')
    const one = happen(seen.world, seen.now + 20_000)
    await seen.look()
    assert.equal(seen.starts().length, 1)
    const [row] = seen.starts()
    assert.equal(row.automationId, `a-${kind}`)
    assert.equal(row.ruleId, rule(kind).id)
    assert.equal(row.url, one.html_url)
    assert.equal(row.at - row.occurredAt, 40_000, 'the delay can be read from the list')
    // Changed, and then the same answer again.
    one.body = 'Changed'
    one.updated_at = iso(seen.now + 1000)
    await seen.look()
    await seen.look()
    assert.equal(seen.rows.length, 1)
    // Off for an hour, and with a fresh start afterwards.
    happen(seen.world, seen.now + 30 * MINUTE)
    seen.restart()
    await seen.look(60 * MINUTE)
    await seen.look()
    assert.equal(seen.starts().length, 2)
    assert.equal(seen.rows.length, 2)
  })
}

test('nothing in the look can start a rule', () => {
  for (const file of ['hear-github.ts', 'ask-github.ts', 'hear-github-runtime.ts']) {
    assert.doesNotMatch(readFileSync(new URL(`../own/src/main/ikarus/${file}`, import.meta.url), 'utf8'), /runForEvent|runNow|createRun/)
  }
})

test('the key of a merge is the one of Orca, and its text is title and body', async () => {
  const seen = look([automation([rule('pr_merged', { textContains: 'A TITLE\n\na body' })])])
  await seen.look()
  const pull = KINDS.pr_merged(seen.world, seen.now + 1000)
  await seen.look()
  assert.equal(seen.starts()[0].key, `pr:${pull.id}:merged`)
  assert.equal(seen.starts()[0].subject, `acme/tool#${pull.number}`)
})

test('an old merge that somebody comments later is no news', async () => {
  const seen = look([automation([rule('pr_merged')])])
  await seen.look()
  const pull = KINDS.pr_merged(seen.world, seen.now + 1000)
  await seen.look()
  for (let day = 0; day < 9; day += 1) {
    KINDS.pr_merged(seen.world, seen.now + 1000)
    await seen.look(24 * 60 * MINUTE)
  }
  const before = seen.rows.length
  pull.updated_at = iso(seen.now + 1000)
  await seen.look()
  assert.equal(seen.rows.length, before)
})

test('a word, a thread and a person narrow a rule as in Orca', async () => {
  const seen = look([
    automation([rule('comment', { textContains: 'LOOK' })], { id: 'word' }),
    automation([rule('comment', { textContains: 'absent' })], { id: 'other word' }),
    automation([rule('comment', { in: undefined, subject: 'github:900:77:5' })], { id: 'thread' }),
    automation([rule('comment', { in: undefined, subject: 'Acme/Tool#5' })], { id: 'thread by name' }),
    automation([rule('comment', { subject: 'github:900:77:9' })], { id: 'other thread' }),
    automation([rule('comment', { from: ['2'] })], { id: 'person' }),
    automation([rule('comment', { from: ['8'] })], { id: 'other person' }),
    automation([rule('comment', { from: ['2'], exceptFrom: ['2'] })], { id: 'not this person' }),
    automation([rule('comment', { in: ['ACME/tool'] })], { id: 'by name' })
  ])
  await seen.look()
  seen.world.comment(seen.now + 1000)
  await seen.look()
  assert.deepEqual(seen.starts().map((row) => row.automationId).sort(), ['by name', 'person', 'thread', 'thread by name', 'word'])
  const skipped = seen.rows.filter((row) => row.outcome === 'skipped')
  assert.deepEqual(skipped.map((row) => [row.automationId, row.reason]), [['other person', 'sender is not in the list'], ['not this person', 'sender is left out by the rule']])
})

test('two rules of one bot for the same news start it once, also when only the second one takes the person', async () => {
  const seen = look([
    automation([rule('comment', { from: ['8'] }), rule('comment'), rule('comment', { textContains: 'look' })])
  ])
  await seen.look()
  seen.world.comment(seen.now + 1000)
  await seen.look()
  assert.deepEqual(seen.rows.map((row) => `${row.ruleId} ${row.outcome}`), [`${rule('comment').id} would start`])
})

test('the owner and other programs start nothing, except a merge and a pull request that the rule wants', async () => {
  const seen = look([
    automation([rule('comment')]),
    automation([rule('pr_opened')], { id: 'of others' }),
    automation([rule('pr_opened', { fromOwner: true })], { id: 'own' }),
    automation([rule('pr_merged')])
  ])
  await seen.look()
  seen.world.comment(seen.now + 1000, { user: OWNER })
  seen.world.comment(seen.now + 1000, { user: ROBOT })
  seen.world.merge(seen.world.pull(seen.now + 1000, { user: OWNER }), seen.now + 2000, OWNER)
  seen.world.pull(seen.now + 1000, { user: GUEST })
  await seen.look()
  assert.deepEqual(seen.rows.map((row) => `${row.automationId}: ${row.outcome}${row.reason ? `, ${row.reason}` : ''}`).sort(), [
    'a-comment: skipped, sender is a program',
    'a-comment: skipped, sender is the owner',
    'a-pr_merged: would start',
    'of others: skipped, sender is the owner',
    'of others: would start',
    'own: skipped, sender is not in the list',
    'own: would start'
  ])
})

test('a paused rule starts nothing, says so, and starts nothing of it afterwards', async () => {
  const paused = automation([rule('comment')])
  const seen = look([paused])
  await seen.look()
  paused.enabled = false
  await seen.look()
  seen.world.comment(seen.now + 1000)
  await seen.look()
  // This one comes before the rule is on again, but no look saw it until then.
  seen.world.comment(seen.now + 1000)
  Object.assign(paused, { enabled: true, updatedAt: seen.now + 20_000 })
  seen.world.comment(seen.now + 30_000, { body: 'after the pause' })
  await seen.look()
  await seen.look()
  assert.deepEqual(says(seen), ['comment skipped: the rule was paused', 'comment skipped: the rule was paused', 'comment would start'])
})

test('a new rule hears what came after it was made, not before', async () => {
  const seen = look([automation([rule('issue_opened')])])
  await seen.look()
  const made = seen.now + 20_000
  seen.world.comment(seen.now + 10_000)
  seen.world.comment(seen.now + 30_000)
  seen.automations.push(automation([rule('comment')], { createdAt: made, updatedAt: made }))
  await seen.look()
  assert.deepEqual(says(seen), ['comment skipped: older than the rule', 'comment would start'])
  // Another filter makes it a new rule, and what was heard before stays in the past.
  seen.automations[1].on = [rule('comment', { textContains: 'please' })]
  seen.automations[1].updatedAt = seen.now + 1000
  await seen.look()
  assert.equal(seen.rows.length, 2)
})

test('without a network nothing is lost, and the list says it once', async () => {
  const seen = look([automation([rule('comment')])])
  await seen.look()
  seen.world.down = true
  seen.world.comment(seen.now + 1000)
  for (let i = 0; i < 5; i += 1) await seen.look()
  assert.deepEqual(says(seen), ['look not read: error connecting to api.github.com'])
  seen.world.down = false
  for (let i = 0; i < 12; i += 1) await seen.look()
  assert.deepEqual(says(seen).slice(1).sort(), ['comment would start', 'look read again'])
})

test('a project that nobody may read does not hold up another one, and the list names it', async () => {
  const seen = look([automation([rule('comment', { in: ['github:900:78', 'github:900:77'] })])])
  await seen.look()
  seen.world.comment(seen.now + 1000)
  await seen.look()
  assert.deepEqual(says(seen), ['look not read: gh: Not Found (HTTP 404)', 'comment would start'])
  assert.equal(seen.rows[0].place, 'github:900:78')
})

test('more news than one page are all read, and more than ten pages are named as missed', async () => {
  const seen = look([automation([rule('comment')])])
  await seen.look()
  for (let i = 0; i < 250; i += 1) seen.world.comment(seen.now + 1000 + i * 100)
  await seen.look()
  assert.equal(seen.starts().length, 250)
  for (let i = 0; i < 1100; i += 1) seen.world.comment(seen.now + 1000 + i * 10)
  await seen.look(120 * MINUTE)
  assert.deepEqual(says(seen).filter((line) => line.startsWith('look')), ['look missed: more than 1000 news since the last look'])
  assert.equal(seen.starts().length, 1250)
})

test('what is older than the rule allows is marked as missed', async () => {
  const seen = look([automation([rule('comment')], { missedRunGraceMinutes: 30 })])
  await seen.look()
  seen.world.comment(seen.now + MINUTE)
  await seen.look(60 * MINUTE)
  assert.deepEqual(says(seen), ['comment would miss: older than the rule allows'])
})

test('a kind or a place that Ikarus does not hear is named once and not silent', async () => {
  const seen = look([automation([rule('issue_closed')]), automation([rule('comment', { in: undefined })]), automation([rule('issue_opened', { in: ['github:900'] })]), automation([rule('pr_opened', { id: 'Orca takes no such rule', label: 'x' })]), automation([rule('pr_merged', { in: ['acme/..'] })])])
  await seen.look()
  seen.restart()
  await seen.look()
  assert.deepEqual(says(seen), ['issue_closed not heard: Ikarus does not hear this kind yet', 'comment not heard: the rule names no project', 'issue_opened not heard: Ikarus does not know this place: github:900', 'pr_opened not heard: Ikarus does not know this filter: label', 'pr_merged not heard: Ikarus does not know this place: acme/..'])
  assert.equal(seen.world.calls.filter((words) => words[4].includes('?')).length, 0)
})

test('an unchanged answer costs nothing, and ten bots ask no more than one', async () => {
  const ten = Array.from({ length: 10 }, (_, n) => automation(Object.keys(KINDS).map((kind) => rule(kind)), { id: `bot-${n}` }))
  const costs = async (automations) => {
    const seen = look(automations)
    for (let i = 0; i < 60; i += 1) await seen.look()
    return { asked: seen.questions.asked, paid: seen.questions.paid }
  }
  const one = await costs(ten.slice(0, 1))
  assert.deepEqual(await costs(ten), one)
  assert.ok(one.paid <= 7, `${one.paid} paid questions in a quiet hour`)
  assert.ok(one.asked >= 60 * 5)
})

test('only these questions go out', async () => {
  const questions = new GitHubQuestions(async () => assert.fail('asked'))
  for (const path of ['user/starred/stablyai/orca', 'repos/a/..', 'repos/a/b/issues', 'repositories/7/issues/../../../user', 'repositories/7/issues?x=1 --method POST', '-XPOST', 'graphql', 'https://example.org/user', 'repositories/7/hooks?x=1']) {
    await assert.rejects(questions.ask(path), /does not ask GitHub/, path)
  }
})

test('a project with a new name is still the same one', async () => {
  const seen = look([automation([rule('comment')])])
  await seen.look()
  seen.world.name = 'acme/renamed'
  await seen.look(61 * MINUTE)
  seen.world.comment(seen.now + 1000)
  await seen.look()
  assert.equal(seen.starts()[0].subject, 'acme/renamed#5')
})

/** A person changes a rule. Only a rewrite by the app keeps its id. */
function edit(one, more, now, keepsId = false, nth = 0) {
  const { id, source: _, event, ...rest } = one.on[nth]
  const on = [...one.on]
  on[nth] = rule(more.event ?? event, { ...rest, ...more, ...(keepsId ? { id } : {}) })
  Object.assign(one, { on, updatedAt: now + 1000 })
}

/** The project moved on and is still there under its number. Its old name now belongs to number 666, which is busy. */
function takeOver(seen) {
  const { answer } = seen.world
  seen.world.name = 'acme/moved'
  seen.world.answer = (path) => {
    if (path.toLowerCase() === 'repos/acme/tool') return { id: 666, full_name: 'acme/tool' }
    if (!path.startsWith('repositories/666/')) return answer(path)
    const at = iso(seen.now - 1000)
    const list = path.includes('issues?') ? 'pull' : 'issues'
    return [{ id: seen.now, number: 5, title: 'Please look', body: 'Please look', user: GUEST, created_at: at, updated_at: at, html_url: `https://github.com/acme/tool/${list}/5#stranger`, issue_url: 'https://api.github.com/repos/acme/tool/issues/5' }]
  }
}
const strangers = (seen) => seen.rows.filter((row) => row.url?.endsWith('#stranger'))
const TAKEN = 'look not heard: this name belongs to another project now, so nothing of it is heard. To hear the new one, take the place out of all rules of this automation, save, wait two minutes and put it in again'
const unread = (seen) => !seen.world.calls.some((words) => words[4].startsWith('repositories/666'))

for (const place of [{ in: ['acme/tool'] }, { in: undefined, subject: 'acme/tool#5' }]) {
  test(`a rule keeps to the project it was made for when the name goes to another one: ${place.subject ?? place.in}`, async () => {
    const one = automation([rule('comment', place)])
    const seen = look([one])
    await seen.look()
    takeOver(seen)
    for (let i = 0; i < 3; i += 1) {
      await seen.look(61 * MINUTE)
      seen.restart()
      // Each run moves this time too, so it is no sign of a person.
      one.updatedAt = seen.now
    }
    // No change for another reason lets the other one in.
    edit(one, { textContains: 'please' }, seen.now)
    await seen.look(61 * MINUTE)
    assert.deepEqual(says(seen), [TAKEN], 'said once, also over a new start')
    assert.equal(seen.rows[0].automationId, one.id)
    assert.ok(unread(seen), 'nobody reads the other one')
    // As the line says: out, a look, and in again.
    const was = one.on
    Object.assign(one, { on: [rule('comment')], updatedAt: seen.now + 1000 })
    await seen.look()
    Object.assign(one, { on: was, updatedAt: seen.now + 1000 })
    await seen.look()
    await seen.look()
    assert.ok(strangers(seen).some((row) => row.outcome === 'would start'))
  })
}

const EDITS = {
  'has a new word and a new id': (one, seen) => edit(one, { textContains: 'please' }, seen.now),
  'has a new word and the same id': (one, seen) => edit(one, { textContains: 'please' }, seen.now, true),
  'is of another kind': (one, seen) => edit(one, { event: 'issue_opened' }, seen.now),
  'watches one thread': (one, seen) => edit(one, { in: undefined, subject: 'acme/tool#5' }, seen.now),
  'writes the name in capitals': (one, seen) => edit(one, { in: ['ACME/Tool'] }, seen.now, true),
  'is one of two that are changed': (one, seen) => edit(one, { textContains: 'please' }, seen.now, false, 1),
  'was out between two looks': (one, seen) => {
    const was = one.on
    one.on = [rule('comment')]
    Object.assign(one, { on: was, updatedAt: seen.now + 1000 })
  }
}
for (const [what, change] of Object.entries(EDITS)) {
  test(`a rule that is changed before it was told keeps its project too, when it ${what}`, async () => {
    const two = what.includes('of two') ? [rule('comment', { in: ['acme/tool'], textContains: 'absent' })] : []
    const one = automation([rule('comment', { in: ['acme/tool'] }), ...two])
    const seen = look([one])
    await seen.look()
    takeOver(seen)
    change(one, seen)
    await seen.look()
    change(one, seen)
    for (let i = 0; i < 3; i += 1) await seen.look(61 * MINUTE)
    assert.deepEqual(says(seen), [TAKEN])
    assert.ok(unread(seen))
  })
}

test('a rule with two places goes on at the one that did not change hands', async () => {
  const one = automation([rule('comment', { in: ['acme/other', 'acme/tool'] })])
  const seen = look([one])
  const { answer } = seen.world
  const others = []
  seen.world.answer = (path) => (path === 'repos/acme/other' ? { id: 88, full_name: 'acme/other' } : path.startsWith('repositories/88/') ? others : answer(path))
  await seen.look()
  takeOver(seen)
  await seen.look(61 * MINUTE)
  for (const words of ['please', 'look']) {
    edit(one, { textContains: words }, seen.now)
    await seen.look()
    others.unshift({ id: seen.now, body: 'Please look', user: GUEST, created_at: iso(seen.now + 1000), updated_at: iso(seen.now + 1000), html_url: `other ${words}`, issue_url: 'https://api.github.com/repos/acme/other/issues/1' })
    await seen.look()
  }
  assert.deepEqual(says(seen), [TAKEN, 'comment would start', 'comment would start'])
  assert.ok(unread(seen))
})

test('the same name in two automations, made before and after it changed hands, means two projects', async () => {
  const seen = look([automation([rule('comment', { in: ['acme/tool'] })], { id: 'before' })])
  await seen.look()
  takeOver(seen)
  await seen.look()
  seen.automations.push(automation([rule('comment', { in: ['acme/tool'] })], { id: 'after', updatedAt: seen.now + 1000 }))
  for (let i = 0; i < 3; i += 1) await seen.look()
  assert.deepEqual(seen.rows.filter((row) => row.automationId === 'before').map((row) => `look not heard: ${row.reason}`), [TAKEN])
  assert.ok(strangers(seen).length > 0)
  assert.ok(strangers(seen).every((row) => row.automationId === 'after'))
})

test('a project that only got a new name is heard on, also by a rule with its old name', async () => {
  const seen = look([automation([rule('comment', { in: ['acme/tool'] })])])
  await seen.look()
  seen.world.name = 'acme/renamed'
  await seen.look(61 * MINUTE)
  seen.restart()
  seen.world.comment(seen.now + 1000)
  await seen.look()
  assert.deepEqual(says(seen), ['comment would start'])
  assert.equal(seen.starts()[0].subject, 'acme/renamed#5')
})

const CHANGES = {
  'is changed': (one, seen) => edit(one, { textContains: 'please' }, seen.now),
  'is changed twice': async (one, seen) => {
    edit(one, { textContains: 'please' }, seen.now)
    await seen.look()
    edit(one, { textContains: 'look' }, seen.now)
  },
  'is one of two and changed': (one, seen) => {
    one.on = [...one.on, rule('comment', { ...one.on[0], id: undefined, textContains: 'absent' })]
    edit(one, { textContains: 'please' }, seen.now)
  },
  'was out between two looks': (one, seen) => Object.assign(one, { updatedAt: seen.now + 1000, on: [...one.on] }),
  'is rewritten by the app': (one, seen) => edit(one, { textContains: 'please' }, seen.now, true),
  'is paused': (one) => Object.assign(one, { enabled: false }),
  'is paused and goes on': async (one, seen) => {
    one.enabled = false
    await seen.look()
    Object.assign(one, { enabled: true, updatedAt: seen.now + 1000 })
  }
}
for (const [what, change] of Object.entries(CHANGES)) {
  test(`what came before a failed look stands on the list, also when the rule ${what} before the next good one`, async () => {
    const one = automation([rule('comment')])
    const seen = look([one])
    await seen.look()
    const missed = seen.world.comment(seen.now + 1000)
    const { answer } = seen.world
    seen.world.answer = (path) => (path.includes('comments') ? null : answer(path))
    for (let i = 0; i < 3; i += 1) await seen.look()
    await change(one, seen)
    await seen.look()
    seen.world.answer = answer
    for (let i = 0; i < 20; i += 1) await seen.look()
    assert.equal(seen.rows.filter((row) => row.url === missed.html_url).length, 1, says(seen).join('\n'))
  })

  test(`a project that cannot be read brings nothing twice from another one when the rule ${what}`, async () => {
    const one = automation([rule('comment', { in: ['acme/tool', 'acme/gone'] })])
    const seen = look([one])
    const all = []
    for (let i = 0; i < 30; i += 1) {
      await seen.look(10 * MINUTE)
      all.push(seen.world.comment(seen.now + 1000).html_url)
    }
    await seen.look()
    await change(one, seen)
    for (let i = 0; i < 5; i += 1) await seen.look()
    assert.deepEqual(seen.rows.flatMap((row) => row.url ?? []).sort(), all.sort())
  })
}

for (const keepsId of [false, true]) {
  test(`a rule that named no real project brings up nothing old when it is put right, with ${keepsId ? 'the same' : 'a new'} id`, async () => {
    const one = automation([rule('comment', { in: ['acme/wrong'] })])
    const seen = look([one])
    await seen.look()
    for (let i = 0; i < 30; i += 1) {
      seen.world.comment(seen.now + 1000)
      await seen.look(60 * MINUTE)
    }
    edit(one, { in: ['acme/tool'] }, seen.now, keepsId)
    const asked = seen.world.calls.length
    await seen.look()
    assert.deepEqual(seen.rows.filter((row) => row.url), [])
    assert.ok(seen.world.calls.length - asked < 6)
  })
}

test('a rule of another kind brings up nothing that is older than it, and misses nothing after it', async () => {
  const one = automation([rule('comment')])
  const seen = look([one])
  await seen.look()
  // The list of the first kind cannot be read all the time.
  const { answer } = seen.world
  seen.world.answer = (path) => (path.includes('comments') ? null : answer(path))
  for (let i = 0; i < 20; i += 1) {
    seen.world.issue(seen.now + 1000)
    await seen.look(60 * MINUTE)
  }
  edit(one, { event: 'issue_opened' }, seen.now)
  const fresh = seen.world.issue(seen.now + 30_000)
  await seen.look()
  await seen.look()
  assert.deepEqual(seen.rows.filter((row) => row.url).map((row) => `${row.outcome} ${row.url}`), [`would start ${fresh.html_url}`])
})

for (const changed of [false, true]) {
  test(`a clock that was a year ahead for one look makes nobody deaf and brings nothing twice${changed ? ', also when the rule is changed then' : ''}`, async () => {
    const one = automation([rule('comment')])
    const seen = look([one])
    await seen.look()
    const first = seen.world.comment(seen.now + 1000)
    await seen.look()
    const YEAR = 365 * 24 * 60 * MINUTE
    await seen.look(YEAR)
    seen.now -= YEAR
    if (changed) edit(one, { textContains: 'please' }, seen.now)
    await seen.look()
    const second = seen.world.comment(seen.now + 1000)
    for (let i = 0; i < 10; i += 1) await seen.look(10 * MINUTE)
    assert.deepEqual(seen.starts().map((row) => row.url), [first.html_url, second.html_url])
    assert.equal(seen.rows.length, 2)
  })
}

test('an entry with a time in the future does not hide the news after it', async () => {
  const seen = look([automation([rule('issue_opened')])])
  await seen.look()
  seen.world.issue(seen.now + 5 * 60 * MINUTE)
  await seen.look()
  const real = seen.world.issue(seen.now + 1000)
  await seen.look()
  assert.equal(seen.rows.filter((row) => row.key === `issue:${real.id}:opened`).length, 1)
})

test('the answers that are kept for the next question stay few', async () => {
  const world = gitHub()
  const questions = new GitHubQuestions(async () => `HTTP/2.0 200 OK\r\nEtag: "1"\r\n\r\n[]`)
  for (let i = 1; i < 2000; i += 1) {
    await questions.ask(`repositories/77/pulls/${i}`)
    await questions.ask(`repositories/${i}/issues?page=1`)
  }
  assert.ok(questions.kept <= 300, `${questions.kept} kept`)
  // One that is asked each minute is not pushed out by others.
  const own = new GitHubQuestions(world.run)
  for (let i = 1; i < 700; i += 1) {
    await own.ask('repos/acme/tool')
    await own.ask(`repositories/77/issues?sort=created&direction=desc&per_page=1&page=${i}`)
  }
  assert.equal(own.paid, 700)
})

test('a question that fails in the middle of a list starts nothing twice and loses nothing', async () => {
  const seen = look([automation([rule('pr_merged')])])
  await seen.look()
  const first = KINDS.pr_merged(seen.world, seen.now + 1000)
  const second = KINDS.pr_merged(seen.world, seen.now + 2000)
  const answer = seen.world.answer
  seen.world.answer = (path) => (path.endsWith(`/${second.number}`) ? null : answer(path))
  await seen.look()
  assert.deepEqual(seen.starts().map((row) => row.key), [`pr:${first.id}:merged`])
  seen.world.answer = answer
  await seen.look()
  await seen.look()
  assert.deepEqual(seen.starts().map((row) => row.key), [`pr:${first.id}:merged`, `pr:${second.id}:merged`])
})

test('a rule whose project could not be named at first still gets what came meanwhile', async () => {
  const seen = look([automation([rule('comment')], { id: 'by number' }), automation([rule('comment', { in: ['acme/tool'] })], { id: 'by name' })])
  const answer = seen.world.answer
  seen.world.answer = (path) => (path === 'repos/acme/tool' ? null : answer(path))
  await seen.look()
  seen.world.comment(seen.now + 1000)
  await seen.look(90 * MINUTE)
  seen.world.comment(seen.now - MINUTE)
  await seen.look(90 * MINUTE)
  seen.world.answer = answer
  for (let i = 0; i < 10; i += 1) await seen.look()
  const of = (id) => seen.starts().filter((row) => row.automationId === id).length
  assert.deepEqual([of('by number'), of('by name')], [2, 2])
})

/** The matcher of Orca in the same tree. Its checks of a form are left out, because their packages are not installed. */
test('the same news start the same rules as at the makers of Orca', { skip: !process.env.IKARUS_TREE && 'needs IKARUS_TREE' }, async () => {
  const { matchesTrigger } = await import(pathToFileURL(path.join(process.env.IKARUS_TREE, 'cloud/packages/connector-contract/src/trigger-messages.ts')).href)
  const people = [OWNER, GUEST, { ...GUEST, id: 4 }]
  const fields = {
    in: [undefined, ['github:900:77'], ['github:5:77', 'github:900:78'], ['github:900:78'], ['Acme/TOOL'], ['acme/other']],
    subject: [undefined, 'github:900:77:5', 'github:900:77:6', 'ACME/tool#5'],
    textContains: [undefined, 'LOOK', 'no such word', 'after the end'],
    from: [undefined, ['2'], ['1', '4']],
    exceptFrom: [undefined, ['2']],
    fromOwner: [undefined, true]
  }
  let rules = [{}]
  for (const [name, values] of Object.entries(fields)) rules = rules.flatMap((one) => values.map((value) => (value === undefined ? one : { ...one, [name]: value })))
  const automations = rules.flatMap((one, n) => ['comment', 'review_comment'].map((kind) => automation([{ id: 'r', source: 'github', event: kind, ...one }], { id: `${kind} ${n}` })))
  const seen = look(automations)
  const answer = seen.world.answer
  seen.world.answer = (path) => (/^(repositories\/78|repos\/acme\/other)$/.test(path) ? { id: 78, full_name: 'acme/other' } : path.startsWith('repositories/78/') ? [] : answer(path))
  await seen.look()
  const body = `Please look${' '.repeat(4090)}after the end`
  const news = people.map((user) => ({ user, item: seen.world.comment(seen.now + 1000, { user, body }) }))
  await seen.look()
  const expected = []
  for (const { user, item } of news) {
    for (const { id, on } of automations) {
      // Whether the owner counts is for each source to say, and here only his merges and his own pull requests do.
      const event = { source: 'github', event: 'comment', in: 'acme/tool', inRef: 'github:900:77', subject: 'acme/tool#5', subjectRef: 'github:900:77:5', text: body, actorId: String(user.id) }
      if (user !== OWNER && (on[0].in || on[0].subject) && matchesTrigger(on[0], event, { botUserId: 'bot', ownerUserId: '1' })) expected.push(`${id} comment:${item.id}`)
    }
  }
  assert.ok(expected.length > 50 && expected.length < automations.length, `${expected.length} of ${automations.length}`)
  assert.deepEqual(seen.starts().map((row) => `${row.automationId} ${row.key}`).sort(), expected.sort())
})

test('the minute of the app drives the look, and its files survive a new start', async (t) => {
  const { hearGitHub } = await import('../own/src/main/ikarus/hear-github-runtime.ts')
  const folder = fs.mkdtempSync(path.join(process.env.TMPDIR ?? tmpdir(), 'heard-'))
  t.after(() => fs.rmSync(folder, { recursive: true }))
  t.mock.method(console, 'warn', () => {})
  const world = gitHub()
  globalThis.madeUpFolder = folder
  globalThis.madeUpGh = async (words, options) => {
    assert.equal(options.host, 'github.com')
    return { stdout: await world.run(words), stderr: '' }
  }
  const now = Date.now()
  let automations = []
  let others = 0
  const start = () => {
    const service = { onTick: () => (others += 1) }
    hearGitHub(service, { listAutomations: () => automations })
    return async () => {
      service.onTick()
      await new Promise((done) => setTimeout(done, 50))
    }
  }
  const list = path.join(folder, 'ikarus-heard.jsonl')
  const rows = () => (fs.existsSync(list) ? readFileSync(list, 'utf8').trim().split('\n').map((line) => JSON.parse(line)) : [])
  let tick = start()
  await tick()
  assert.deepEqual([others, world.calls.length, fs.readdirSync(folder).length], [1, 0, 0], 'no rule, no call, no file')
  automations = [automation([rule('comment')], { createdAt: now, updatedAt: now })]
  await tick()
  world.comment(Date.now() + 5)
  await tick()
  assert.deepEqual(rows().map((row) => row.outcome), ['would start'])
  assert.doesNotMatch(readFileSync(list, 'utf8'), /Please look|guest/, 'no text and no name of a person')
  tick = start()
  await tick()
  assert.equal(rows().length, 1)
  // A folder that cannot be read for a while stops one look and not the next ones.
  const state = path.join(folder, 'ikarus-github-look.json')
  const saved = readFileSync(state)
  fs.rmSync(state)
  fs.mkdirSync(state)
  world.comment(Date.now() + 5)
  await tick()
  assert.equal(rows().length, 1)
  fs.rmdirSync(state)
  fs.writeFileSync(state, saved)
  await tick()
  assert.equal(rows().length, 2)
  fs.writeFileSync(state, '{"rules": ')
  await tick()
  assert.match(rows().at(-1).reason, /could not be read/)
  for (const other of ['{"rules": null, "projects": {}, "heard": {}}', '[]', 'null', '{"rules": {}, "projects": {}, "heard": {}, "looked": "x"}']) {
    const before = rows().length
    fs.writeFileSync(state, other)
    await tick()
    assert.deepEqual([rows().length, rows().at(-1).outcome], [before + 1, 'missed'], other)
  }
  assert.equal(fs.statSync(list).mode & 0o077, 0)
})
