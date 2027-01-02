// The look at GitHub with made-up news: node --test fork/test/hear-github.test.mjs
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { builtinModules, registerHooks, stripTypeScriptTypes } from 'node:module'
import fs, { readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import test from 'node:test'
import { pathToFileURL } from 'node:url'

/** Says yes to each form, with the names that a file of Orca wants from a package that is not installed here. */
function missingPackage(name, file) {
  const text = readFileSync(new URL(file), 'utf8')
  const names = [...text.matchAll(/import\s+(?:type\s+)?(?:\*\s*as\s+(\w+)|\w*\s*,?\s*(?:\{([^}]*)\})?)\s*from\s*'([^']+)'/g)]
    .filter((found) => found[3] === name)
    .flatMap(([, all, some = '']) => (all ? [...text.matchAll(new RegExp(`\\b${all}\\s*\\.\\s*(\\w+)`, 'g'))].map((found) => found[1]) : some.split(',')))
    .map((one) => one.trim().replace(/^type\s+/, '').split(/\s+as\s+/)[0])
  const any = 'const any = new Proxy(function () {}, { get: (_, name) => (name === Symbol.toPrimitive ? () => "" : any), apply: () => any, construct: () => any })'
  return `data:text/javascript,${encodeURIComponent(`${any}; export default any; ${[...new Set(names)].filter(Boolean).map((one) => `export { any as ${one} }`).join(';')}`)}`
}

/** What the binding takes from the app: the program gh, the data folder and the lock on it. */
const PARTS_OF_THE_APP = `data:text/javascript,${encodeURIComponent('export const ghExecFileAsync = (...all) => globalThis.madeUpGh(...all); export const getDataFile = () => globalThis.madeUpFolder + "/orca-data.json"; export const acquireOrcadInstanceLock = (...all) => globalThis.madeUpLock(...all)')}`
const TREE = process.env.IKARUS_TREE
/** The real lock of Orca reads its file with this package, so the tree needs it installed. */
const REAL_LOCK = TREE && fs.existsSync(path.join(TREE, 'node_modules/zod')) && 'src/main/orcad/instance-lock/orcad-instance-lock.ts'
const REAL = /\/shared\/|\/(ask-github|github-news|news-run|hear-github|heard-files|orcad-unexpected-exit)$|\/orcad-[\w-]*lock[\w-]*$|\/orcad-(data-root|process)-[\w-]+$|\/parse-linux-start-ticks$|\/endpoint\/identity\/|\/profile-state\/access\//
registerHooks({
  resolve: (name, context, next) => {
    if (!context.parentURL?.endsWith('.ts')) return next(name, context)
    if (name === 'zod' && REAL_LOCK) return next(name, context)
    if (name === '@orca/process-host' && REAL_LOCK) return next(pathToFileURL(path.join(TREE, 'src/packages/process-host/src/run-process.ts')).href, context)
    // Only Windows needs it, and it wants a built part.
    if (name.startsWith('#shared/secure-storage/')) return next(missingPackage(name, context.parentURL), context)
    if (name === '#shared/automation-event-triggers' && !TREE) return next('data:text/javascript,export const automationEventKind = (source, event) => ({ source, event })', context)
    if (name.startsWith('#shared/')) return next(pathToFileURL(path.join(TREE, 'src/shared', `${name.slice(8)}.ts`)).href, context)
    if (context.parentURL.includes('/fork/own/') && name.startsWith('../')) return next(PARTS_OF_THE_APP, context)
    // Of the app itself only the lock is real. What lies behind it is a stand-in.
    if (name.startsWith('.') && context.parentURL.includes('/src/main/') && !REAL.test(new URL(name, context.parentURL).pathname)) return next(missingPackage(name, context.parentURL), context)
    if (name.startsWith('.')) return next(`${name.replace(/\.js$/, '')}.ts`, context)
    return next(name.startsWith('node:') || name.startsWith('data:') || name.startsWith('file:') || builtinModules.includes(name) ? name : missingPackage(name, context.parentURL), context)
  },
  load: (url, context, next) =>
    url.endsWith('.ts') ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) } : next(url, context)
})
const { HearGitHub, EMPTY_STATE } = await import('../own/src/main/ikarus/hear-github.ts')
const { GitHubQuestions } = await import('../own/src/main/ikarus/ask-github.ts')

/** As the lock of Orca for a data folder: the second one is refused until the first one lets go. */
const locked = new Set()
globalThis.madeUpLock = (folder) => {
  if (locked.has(folder)) throw new Error('held')
  locked.add(folder)
  return { release: () => locked.delete(folder) }
}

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
  const world = { all, calls: [], down: false, name: 'acme/tool', id: 1000, seenBy: { private: true, visibility: 'private' } }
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
    if (path === 'project') return { id: 77, full_name: world.name, ...world.seenBy }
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

/** The only target that news may start. */
const ALONE = { botId: 'b', runsIn: 'new', resultsTo: 'none' }

function look(automations, world = gitHub()) {
  const seen = { rows: [], now: START, state: structuredClone(EMPTY_STATE), world, automations }
  const make = () => {
    seen.questions = new GitHubQuestions(world.run)
    seen.ear = new HearGitHub({
      automations: () => seen.automations,
      ask: (path) => seen.questions.ask(path),
      readState: () => (seen.files ? seen.files.readState() : structuredClone(seen.state)),
      writeState: (state) => (seen.files ? seen.files.writeState(state) : (seen.state = structuredClone(state))),
      note: (row) => seen.rows.push(row),
      switchedOn: () => new Set(seen.on ?? []),
      start: (...words) => seen.start(...words),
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

/** The binding in a made-up app with one automation for each kind. Whatever else it takes from the app is written down. */
async function bound(t, switches) {
  const { hearGitHub } = await import('../own/src/main/ikarus/hear-github-runtime.ts')
  const folder = fs.mkdtempSync(path.join(process.env.TMPDIR ?? tmpdir(), 'heard-'))
  t.after(() => fs.rmSync(folder, { recursive: true }))
  const world = gitHub()
  globalThis.madeUpFolder = folder
  // Each call reads, `world.run` looks at that.
  globalThis.madeUpGh = async (words) => ({ stdout: await world.run(words), stderr: '' })
  if (switches !== undefined) fs.writeFileSync(path.join(folder, 'ikarus-news.json'), switches)
  const all = [...Object.keys(KINDS), 'review', 'deploy_finished', 'issue_closed']
  const now = Date.now()
  const automations = all.map((kind) => automation([rule(kind), { id: 'call', source: 'webhook', event: 'call' }], { bot: ALONE, createdAt: now, updatedAt: now, missedRunGraceMinutes: 1e9 }))
  const touched = []
  const only = (name, parts) =>
    new Proxy(parts, {
      get: (one, part) => (part in one ? one[part] : (touched.push(`${name}.${String(part)}`), () => assert.fail(`${name}.${String(part)}`))),
      set: (one, part, value) => (part in one || touched.push(`${name}.${String(part)}=`), Reflect.set(one, part, value))
    })
  const service = only('service', { onTick: null, stop: () => {} })
  const started = []
  const runForEvent = async (id, event) => (started.push([id, event]), { id: `run-${started.length}`, status: 'dispatching' })
  const app = { parts: only('parts', { commands: only('commands', { automations: only('automations', { runForEvent }) }) }) }
  hearGitHub(service, only('store', { listAutomations: () => automations }), only('runtime', app))
  t.after(() => service.stop())
  const minute = async () => {
    service.onTick()
    await new Promise((done) => setTimeout(done, 60))
  }
  await minute()
  for (const happen of Object.values(KINDS)) happen(world, Date.now() + 5)
  await minute()
  await minute()
  assert.deepEqual(touched, [])
  const rows = readFileSync(path.join(folder, 'ikarus-heard.jsonl'), 'utf8').trim().split('\n').map((line) => JSON.parse(line))
  return { folder, rows, started }
}

for (const [what, switches] of Object.entries({ 'is missing': undefined, 'names no kind': '{"starts": []}', 'names only kinds that are not heard': '{"starts": ["review", "constructor"]}' })) {
  test(`no news of any kind starts a bot while the switch ${what}`, async (t) => {
    const { folder, rows, started } = await bound(t, switches)
    assert.deepEqual(started, [])
    assert.deepEqual(new Set(rows.filter((row) => row.outcome === 'would start').map((row) => row.kind)), new Set(Object.keys(KINDS)))
    assert.deepEqual(rows.filter((row) => row.outcome !== 'would start').map((row) => `${row.kind} ${row.outcome}`), ['review not heard', 'deploy_finished not heard', 'issue_closed not heard'])
    assert.deepEqual(fs.readdirSync(folder).sort(), ['ikarus-github-look.json', 'ikarus-github-projects.json', 'ikarus-heard.jsonl', ...(switches ? ['ikarus-news.json'] : [])])
  })
}

test('only the kinds that the owner switched on start a bot, in the form in which the app takes news', async (t) => {
  const { rows, started } = await bound(t, '{"starts": ["comment"]}')
  assert.deepEqual(started.map(([id, event]) => `${id} ${event.source} ${event.event}`), ['a-comment github comment'])
  const row = rows.find((one) => one.kind === 'comment')
  assert.deepEqual([row.outcome, row.runId], ['started', 'run-1'])
  const [, event] = started[0]
  const { key, subject, url, occurredAt, ...rest } = event
  assert.deepEqual([key, subject, url, occurredAt], [row.key, row.subject, row.url, row.occurredAt])
  assert.deepEqual(rest, { source: 'github', event: 'comment', triggerId: row.ruleId, text: 'Please look', place: 'acme/tool', actor: 'guest', actorId: '2' })
  assert.equal(rows.filter((one) => one.outcome === 'would start').length, Object.keys(KINDS).length - 1, 'the other kinds are only written down')
})

test('a switch that cannot be read starts nothing, and the list names it', async (t) => {
  for (const switches of ['{"starts": ["comm', '{"starts": 1}', '[]', 'null']) {
    const { rows, started } = await bound(t, switches)
    assert.deepEqual(started, [], switches)
    assert.ok(rows.some((row) => row.outcome === 'not read' && /ikarus-news\.json cannot be read/.test(row.reason)), switches)
  }
})

test('news start a bot only where no strangers can write, and the list says why not', async () => {
  const open = [{ private: false, visibility: 'public' }, { private: true, visibility: 'internal' }, { private: true, visibility: undefined }, { private: undefined, visibility: 'private' }, { private: 'true', visibility: 'private' }, {}]
  for (const seenBy of open) {
    const seen = look([automation([rule('comment')], { bot: ALONE })])
    seen.on = ['comment']
    seen.start = () => assert.fail('started')
    await seen.look()
    seen.world.seenBy = seenBy
    seen.world.comment(seen.now + 1000)
    await seen.look()
    await seen.look()
    assert.deepEqual(says(seen), ['comment not started: strangers can write in this project, or GitHub does not say who can'], JSON.stringify(seenBy))
  }
})

test('a project that becomes public starts nothing from then on', async () => {
  const seen = look([automation([rule('comment')], { bot: ALONE })])
  const started = []
  seen.on = ['comment']
  seen.start = async (id, by) => (started.push(by.key), { outcome: 'started', runId: 'x' })
  await seen.look()
  const first = seen.world.comment(seen.now + 1000)
  await seen.look()
  seen.world.seenBy = { private: false, visibility: 'public' }
  seen.world.comment(seen.now + 1000)
  await seen.look()
  assert.deepEqual(started, [`comment:${first.id}`])
  assert.deepEqual(seen.rows.map((row) => row.outcome), ['started', 'not started'])
})

test('while GitHub does not say who can write nothing starts, and afterwards it starts once', async () => {
  const seen = look([automation([rule('comment')], { bot: ALONE })])
  const started = []
  seen.on = ['comment']
  seen.start = async (id, by) => (started.push(by.key), { outcome: 'started', runId: 'x' })
  await seen.look()
  const one = seen.world.comment(seen.now + 1000)
  const { answer } = seen.world
  seen.world.answer = (asked) => (asked === 'repositories/77' ? null : answer(asked))
  await seen.look()
  assert.deepEqual(started, [])
  assert.deepEqual(seen.rows.map((row) => row.outcome), ['not read'])
  seen.world.answer = answer
  for (let i = 0; i < 4; i += 1) await seen.look()
  assert.deepEqual(started, [`comment:${one.id}`])
})

test('a rule that runs in an existing chat or sends its result somewhere is not started, and the list says why', async () => {
  const targets = [undefined, {}, { botId: 'b' }, { runsIn: 'chat', resultsTo: 'none' }, { runsIn: 'new' }, { runsIn: 'new', resultsTo: 'chat' }, { runsIn: 'new', resultsTo: 'owner' }, { runsIn: 'new', resultsTo: 'thread' }, { runsIn: 'new', resultsTo: { channel: 'C1' } }]
  const bots = targets.filter(Boolean)
  const seen = look([...bots.map((bot, at) => automation([rule('comment')], { id: `bad-${at}`, bot })), automation([rule('comment')], { id: 'good', bot: ALONE })])
  const started = []
  seen.on = ['comment']
  seen.start = async (id) => (started.push(id), { outcome: 'started', runId: 'x' })
  await seen.look()
  seen.world.comment(seen.now + 1000)
  await seen.look()
  assert.deepEqual(started, ['good'])
  const bad = seen.rows.filter((row) => row.automationId !== 'good')
  assert.equal(bad.length, bots.length)
  for (const row of bad) assert.match(`${row.outcome}: ${row.reason}`, /^not started: News from GitHub start a bot only when the rule opens a new chat and sends its result nowhere/)
})

test('a start that fails stands on the list with its reason and holds up no other one', async () => {
  const seen = look([automation([rule('comment')], { id: 'bad', bot: ALONE }), automation([rule('comment')], { id: 'good', bot: ALONE })])
  const started = []
  seen.on = ['comment']
  seen.start = async (id) => {
    if (id === 'bad') throw new Error('disk full')
    started.push(id)
    return { outcome: 'started', runId: 'x' }
  }
  await seen.look()
  seen.world.comment(seen.now + 1000)
  await seen.look()
  await seen.look()
  assert.deepEqual(started, ['good'])
  assert.deepEqual(seen.rows.map((row) => `${row.automationId} ${row.outcome} ${row.reason ?? ''}`), ['bad not started disk full', 'good started '])
})

test('news that one rule refuses or that are too late for it start only the other one', async () => {
  const late = { missedRunGraceMinutes: 1, bot: ALONE }
  const seen = look([automation([rule('comment', { from: ['9'] })], { id: 'refuses', bot: ALONE }), automation([rule('comment')], { id: 'late', ...late }), automation([rule('comment')], { id: 'good', bot: ALONE })])
  const started = []
  seen.on = ['comment']
  seen.start = async (id) => (started.push(id), { outcome: 'started', runId: 'x' })
  await seen.look()
  seen.world.comment(seen.now + 1000)
  await seen.look(10 * MINUTE)
  assert.deepEqual(started, ['good'])
  assert.deepEqual(seen.rows.map((row) => `${row.automationId} ${row.outcome}`), ['refuses skipped', 'late would miss', 'good started'])
})

test('switching a kind on does not bring the past back', async () => {
  const seen = look([automation([rule('comment')], { bot: ALONE })])
  const started = []
  seen.start = async (id, by) => (started.push(by.key), { outcome: 'started', runId: 'x' })
  await seen.look()
  seen.world.comment(seen.now + 1000)
  await seen.look()
  seen.on = ['comment']
  await seen.look()
  const second = seen.world.comment(seen.now + 1000)
  await seen.look()
  await seen.look()
  assert.deepEqual(started, [`comment:${second.id}`])
})

test('the list says what the app made of a start', async () => {
  const { starter } = await import('../own/src/main/ikarus/hear-github-runtime.ts')
  const made = (run) => starter({ parts: { commands: { automations: { runForEvent: async () => run } } } })('a', { kind: 'comment', key: 'k' })
  assert.deepEqual(await made({ id: '1', status: 'dispatching' }), { outcome: 'started', runId: '1' })
  assert.deepEqual(await made({ id: '2', status: 'skipped_missed', error: 'too late' }), { outcome: 'not started', reason: 'too late', runId: '2' })
  assert.deepEqual(await made({ id: '3', status: 'dispatch_failed', error: null }), { outcome: 'not started', reason: 'dispatch_failed', runId: '3' })
  assert.deepEqual(await made(null), { outcome: 'not started', reason: 'the automation does not take it' })
  if (TREE) await assert.rejects(starter({})('a', { kind: 'review_requested_by_nobody', key: 'k' }), /does not know/)
})

test('the look has no other part of the app in its hands than the start of a run', () => {
  const files = ['hear-github.ts', 'ask-github.ts', 'github-news.ts', 'heard-files.ts', 'news-run.ts', 'hear-github-runtime.ts']
  const taken = files.flatMap((file) => {
    const code = readFileSync(new URL(`../own/src/main/ikarus/${file}`, import.meta.url), 'utf8')
    assert.doesNotMatch(code, /runNow|createRun/)
    assert.equal(code.includes('runForEvent'), file === 'hear-github-runtime.ts')
    assert.doesNotMatch(code, /\bimport\s*\(|\brequire\b/)
    return [...code.matchAll(/^import (?!type\b).*? from '([^']+)'$/gm)].map((found) => found[1])
  })
  assert.deepEqual([...new Set(taken)].filter((name) => !name.startsWith('./')).sort(), [
    '#shared/automation-event-triggers',
    '../git/command-runner/hosted-cli/gh-exec-file',
    '../orcad/instance-lock/orcad-instance-lock',
    '../persistence/loading-store/user-data-path',
    'node:fs',
    'node:path'
  ])
  const { text } = JSON.parse(readFileSync(new URL('../seam/news/github.json', import.meta.url), 'utf8'))
  assert.deepEqual(text.slice(1), ['hearGitHub(service, store, runtime)'])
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
  assert.ok(one.paid <= 8, `${one.paid} paid questions in a quiet hour`)
  assert.ok(one.asked >= 60 * 5)
})

test('only these questions go out', async () => {
  const questions = new GitHubQuestions(async () => assert.fail('asked'))
  for (const path of ['user/starred/stablyai/orca', 'repos/a/..', 'repos/a/b/issues', 'repositories/7/issues/../../../user', 'repositories/7/issues?x=1 --method POST', '-XPOST', 'graphql', 'https://example.org/user', 'repositories/7/hooks?x=1', 'repositories/7/deployments?x=1', 'repositories/7/pulls/5/reviews?x=1', 'repositories/7/pulls/5/merge?x=1']) {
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
    if (['repos/acme/tool', 'repositories/666'].includes(path.toLowerCase())) return { id: 666, full_name: 'acme/tool' }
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

const RESPELLED = {
  'by its number': (one, seen) => edit(one, { in: ['github:900:77'] }, seen.now),
  'by its new name': (one, seen) => {
    seen.world.name = 'acme/moved'
    edit(one, { in: ['acme/moved'] }, seen.now)
  }
}
for (const [what, change] of Object.entries(RESPELLED)) {
  test(`what came while GitHub gave no answer is not lost when the rule names the project ${what} then`, async () => {
    const one = automation([rule('comment', { in: ['acme/tool'] })])
    const seen = look([one])
    const { answer } = seen.world
    seen.world.answer = (path) => answer(path.replace(/^repos\/acme\/moved$/, 'repos/acme/tool'))
    await seen.look()
    seen.world.down = true
    const lost = seen.world.comment(seen.now + 1000)
    await seen.look()
    change(one, seen)
    for (let i = 0; i < 3; i += 1) await seen.look(10 * MINUTE)
    seen.world.down = false
    for (let i = 0; i < 3; i += 1) await seen.look(61 * MINUTE)
    assert.deepEqual(seen.rows.filter((row) => row.url).map((row) => `${row.outcome} ${row.url}`), [`skipped ${lost.html_url}`])
  })
}

test('what came while GitHub gave no answer is not lost when the kind is changed and changed back then', async () => {
  const one = automation([rule('comment')])
  const seen = look([one])
  await seen.look()
  seen.world.down = true
  const lost = seen.world.comment(seen.now + 1000)
  await seen.look()
  edit(one, { event: 'issue_opened' }, seen.now)
  await seen.look()
  await seen.look()
  edit(one, { event: 'comment' }, seen.now)
  await seen.look()
  seen.world.down = false
  for (let i = 0; i < 3; i += 1) await seen.look(61 * MINUTE)
  assert.deepEqual(seen.rows.filter((row) => row.url).map((row) => row.url), [lost.html_url])
})

test('a kind that was not wanted for a week brings up nothing of that week', async () => {
  const one = automation([rule('comment')])
  const seen = look([one])
  await seen.look()
  edit(one, { event: 'issue_opened' }, seen.now)
  for (let i = 0; i < 7; i += 1) {
    await seen.look(24 * 60 * MINUTE)
    seen.world.comment(seen.now)
  }
  await seen.look()
  edit(one, { event: 'comment' }, seen.now)
  for (let i = 0; i < 3; i += 1) await seen.look()
  assert.deepEqual(seen.rows, [])
})

test('a saved rule of an older form counts as a new one and is heard', async () => {
  const seen = look([automation([rule('comment', { in: ['acme/tool'] })])])
  await seen.look()
  const { places: _, ...state } = seen.state
  state.rules = Object.fromEntries(Object.entries(state.rules).map(([id, { of, since }]) => [id, { of, since, upTo: {} }]))
  state.projects = { 'acme/tool': Object.values(state.projects)[0] }
  seen.state = state
  await seen.look()
  const one = seen.world.comment(seen.now + 1000)
  await seen.look()
  await seen.look()
  assert.deepEqual(says(seen), ['comment would start'])
  assert.equal(seen.rows[0].url, one.html_url)
})

test('a clock that is set back by hours brings nothing twice', async () => {
  const seen = look([automation([rule('comment')])])
  await seen.look()
  const all = []
  for (let i = 0; i < 10; i += 1) {
    all.push(seen.world.comment(seen.now + 1000).html_url)
    await seen.look(30 * MINUTE)
  }
  seen.now -= 5 * 60 * MINUTE
  for (let i = 0; i < 15; i += 1) await seen.look(30 * MINUTE)
  assert.deepEqual(seen.rows.flatMap((row) => row.url ?? []), all)
})

test('a clock that was days ahead in a failed look does not hold up the next ones', async () => {
  const seen = look([automation([rule('comment', { in: ['acme/tool'] })])])
  await seen.look()
  const DAYS = 3 * 24 * 60 * MINUTE
  seen.world.down = true
  await seen.look(DAYS)
  seen.world.down = false
  seen.now -= DAYS
  const one = seen.world.comment(seen.now + 1000)
  await seen.look()
  assert.deepEqual(seen.starts().map((row) => row.url), [one.html_url])
})

for (const beside of [[], [rule('comment')]]) {
  test(`a rule whose thread and places disagree brings up nothing old when it is put right${beside.length ? ', also beside a good one' : ''}`, async () => {
    const one = automation([rule('comment', { subject: 'acme/tool#5', in: ['acme/two'] }), ...beside])
    const seen = look([one])
    const { answer } = seen.world
    seen.world.answer = (path) => (path === 'repos/acme/two' ? { id: 88, full_name: 'acme/two' } : answer(path))
    await seen.look()
    for (let i = 0; i < 48; i += 1) {
      seen.world.comment(seen.now + 1000)
      await seen.look(60 * MINUTE)
    }
    edit(one, { in: ['acme/tool'] }, seen.now)
    for (let i = 0; i < 3; i += 1) await seen.look()
    assert.equal(seen.rows.length, beside.length * 48)
  })
}

test('a second rule that finds its project only after two days brings nothing twice', async () => {
  const seen = look([automation([rule('comment'), rule('comment', { in: ['acme/tool'] })])])
  const { answer } = seen.world
  seen.world.answer = (path) => (path === 'repos/acme/tool' ? null : answer(path))
  await seen.look()
  const all = []
  for (let i = 0; i < 50; i += 1) {
    all.push(seen.world.comment(seen.now + 1000).html_url)
    await seen.look(60 * MINUTE)
  }
  seen.world.answer = answer
  for (let i = 0; i < 3; i += 1) await seen.look(10 * MINUTE)
  assert.deepEqual(seen.rows.flatMap((row) => row.url ?? []), all)
})

test('a take-over is noticed also when the clock was a year ahead at the last look for the name', async () => {
  const seen = look([automation([rule('comment', { in: ['acme/tool'] })])])
  await seen.look()
  const YEAR = 365 * 24 * 60 * MINUTE
  await seen.look(YEAR)
  seen.now -= YEAR
  takeOver(seen)
  await seen.look()
  await seen.look(61 * MINUTE)
  assert.deepEqual(says(seen), [TAKEN])
  assert.ok(unread(seen))
})

test('a project that no rule named for ten days brings up nothing old, also beside a name that leads nowhere', async () => {
  const typo = rule('comment', { in: ['acme/typo'] })
  const one = automation([rule('comment'), typo])
  const seen = look([one])
  await seen.look()
  Object.assign(one, { on: [typo], updatedAt: seen.now + 1000 })
  for (let i = 0; i < 10; i += 1) {
    await seen.look(24 * 60 * MINUTE)
    seen.world.comment(seen.now)
  }
  await seen.look()
  Object.assign(one, { on: [rule('comment'), typo], updatedAt: seen.now + 1000 })
  for (let i = 0; i < 3; i += 1) await seen.look()
  assert.deepEqual(seen.rows.filter((row) => row.url), [])
})

test('a rule whose thread and places disagree takes nothing from a good one that could not read its list', async () => {
  const seen = look([automation([rule('comment', { subject: 'acme/tool#5', in: ['acme/two'] }), rule('comment', { in: ['acme/tool'] })])])
  const { answer } = seen.world
  let down = false
  seen.world.answer = (path) => (path === 'repos/acme/two' ? { id: 88, full_name: 'acme/two' } : down && path.includes('comments') ? null : answer(path))
  await seen.look()
  down = true
  const one = seen.world.comment(seen.now + 1000)
  for (let i = 0; i < 5; i += 1) await seen.look(60 * MINUTE)
  down = false
  for (let i = 0; i < 3; i += 1) await seen.look(10 * MINUTE)
  assert.deepEqual(seen.starts().map((row) => row.url), [one.html_url])
})

test('a bot that the app leaves out of its list for a while keeps its project and its place', async () => {
  const one = automation([rule('comment', { in: ['acme/tool'] })])
  const other = automation([rule('issue_opened')])
  const seen = look([one, other])
  await seen.look()
  const all = [seen.world.comment(seen.now + 1000)]
  seen.automations = [other]
  await seen.look(61 * MINUTE)
  await seen.look(61 * MINUTE)
  seen.automations = [one, other]
  await seen.look()
  assert.deepEqual(seen.starts().map((row) => row.url), [all[0].html_url])
  takeOver(seen)
  seen.automations = [other]
  await seen.look(61 * MINUTE)
  seen.automations = [one, other]
  for (let i = 0; i < 3; i += 1) await seen.look(61 * MINUTE)
  assert.deepEqual(says(seen).slice(1), [TAKEN])
  assert.ok(unread(seen))
  // Gone for good it is forgotten, so the file does not grow.
  seen.automations = [other]
  for (let i = 0; i < 9; i += 1) await seen.look(24 * 60 * MINUTE)
  assert.deepEqual([...new Set(['places', 'read', 'rules'].flatMap((part) => Object.keys(seen.state[part])).map((id) => id.split(' ')[0]))], [other.id])
})

/** At its start the app puts numbers in place of names and writes each name beside its number. */
function renumber(one, number, label, now) {
  const put = (text) => text.replace(/^acme\/tool(?:#(\d+))?$/, (_, thread) => `github:900:${number}${thread ? `:${thread}` : ''}`)
  one.on = one.on.map(({ id: _, source: __, event, ...rest }) => {
    const places = { ...(rest.in ? { in: rest.in.map(put) } : {}), ...(rest.subject ? { subject: put(rest.subject) } : {}) }
    const made = rule(event, { in: undefined, ...rest, ...places })
    const [ref] = places.subject ? [places.subject] : places.in
    return label ? { ...made, names: { [ref]: places.subject ? `${label}#5` : label } } : made
  })
  one.updatedAt = now + 1000
}
const SWAPPED = 'look not heard: a number of another project came in place of a name of this automation, so nothing of it is heard. If that project is right, take the place out of all rules of this automation, save, wait two minutes and put it in again'

for (const [what, place, label, before] of [
  ['with its name', { in: ['acme/tool'] }, 'acme/tool'],
  ['with its name in capitals', { in: ['acme/tool'] }, 'ACME/Tool'],
  ['without a name', { in: ['acme/tool'] }],
  ['for one thread', { in: undefined, subject: 'acme/tool#5' }, 'acme/tool'],
  ['after the take-over was told', { in: ['acme/tool'] }, 'acme/tool', [TAKEN]],
  ['before the project was ever found', { in: ['acme/tool'] }, 'acme/tool', []]
]) {
  test(`a number of somebody else that the app puts in place of a name is not heard, ${what}`, async () => {
    const one = automation([rule('comment', place)])
    const seen = look([one])
    const never = what.startsWith('before')
    seen.world.down = never
    await seen.look()
    takeOver(seen)
    if (before && !never) await seen.look(61 * MINUTE)
    renumber(one, 666, label, seen.now)
    await seen.look()
    seen.world.down = false
    for (let i = 0; i < 3; i += 1) {
      seen.restart()
      await seen.look(61 * MINUTE)
    }
    assert.deepEqual(says(seen).filter((line) => !/not read|read again/.test(line)), [...(before ?? []), SWAPPED])
    assert.ok(unread(seen))
    // The person says that this project is right.
    const was = one.on
    Object.assign(one, { on: [rule('comment')], updatedAt: seen.now + 1000 })
    await seen.look()
    Object.assign(one, { on: was, updatedAt: seen.now + 1000 })
    await seen.look()
    await seen.look()
    assert.ok(strangers(seen).some((row) => row.outcome === 'would start'))
  })
}

test('the right number in place of a name goes on, and another project that a person picks is heard', async () => {
  const one = automation([rule('comment', { in: ['acme/tool'] })])
  const seen = look([one])
  await seen.look()
  seen.world.name = 'acme/moved'
  renumber(one, 77, 'acme/moved', seen.now)
  await seen.look()
  const first = seen.world.comment(seen.now + 1000)
  await seen.look()
  const { answer } = seen.world
  seen.world.answer = (path) => (path === 'repositories/88' ? { id: 88, full_name: 'acme/two' } : answer(path.replace('repositories/88/', 'repositories/77/')))
  edit(one, { in: ['github:900:88'] }, seen.now)
  one.on[0].names = { 'github:900:88': 'acme/two' }
  await seen.look()
  const second = seen.world.comment(seen.now + 1000)
  await seen.look()
  assert.deepEqual(seen.rows.map((row) => `${row.outcome} ${row.url}`), [`would start ${first.html_url}`, `would start ${second.html_url}`])
})

test('a second project that a person picks beside a name or in its place is heard', async () => {
  const one = automation([rule('comment', { in: ['acme/tool'] })])
  const seen = look([one])
  const { answer } = seen.world
  seen.world.answer = (path) => (/^repositories\/(88|99)$/.test(path) ? { id: Number(path.slice(-2)), full_name: 'acme/two' } : answer(path.replace(/repositories\/(88|99)\//, 'repositories/77/')))
  await seen.look()
  // Beside the name, written without a label.
  one.on = [...one.on, rule('issue_opened', { in: ['github:900:88'] })]
  one.updatedAt = seen.now + 1000
  await seen.look()
  const first = seen.world.issue(seen.now + 1000)
  await seen.look()
  // In place of the name, picked in the window, which writes the other name beside it.
  one.on = [{ ...rule('issue_opened', { in: ['github:900:99'] }), names: { 'github:900:99': 'acme/two' } }]
  one.updatedAt = seen.now + 1000
  await seen.look()
  const second = seen.world.issue(seen.now + 1000)
  await seen.look()
  assert.deepEqual(seen.rows.map((row) => `${row.outcome} ${row.url}`), [`would start ${first.html_url}`, `would start ${second.html_url}`])
})

const LOST = {
  'is gone': (file) => fs.rmSync(file),
  'is cut off': (file) => fs.writeFileSync(file, '{"rules": ')
}
for (const [what, lose] of Object.entries(LOST)) {
  test(`a rule keeps to its project also when the file with the last look ${what}`, async (t) => {
    const { heardFiles } = await import('../own/src/main/ikarus/heard-files.ts')
    const folder = fs.mkdtempSync(path.join(process.env.TMPDIR ?? tmpdir(), 'heard-'))
    t.after(() => fs.rmSync(folder, { recursive: true }))
    const seen = look([automation([rule('comment', { in: ['acme/tool'] })])])
    seen.files = heardFiles(folder)
    const numbers = path.join(folder, 'ikarus-github-projects.json')
    await seen.look()
    await seen.look()
    // Alone it is no loss, and it is written again.
    fs.rmSync(numbers)
    seen.files = heardFiles(folder)
    await seen.look()
    lose(path.join(folder, 'ikarus-github-look.json'))
    seen.files = heardFiles(folder)
    seen.restart()
    const before = readFileSync(numbers)
    fs.writeFileSync(numbers, '{"a')
    takeOver(seen)
    await assert.rejects(seen.look(), /ikarus-github-projects.json cannot be read/)
    assert.ok(unread(seen), 'without the numbers nobody asks')
    assert.ok(!fs.existsSync(path.join(folder, 'ikarus-heard.jsonl')), 'and no line says that it listens')
    fs.writeFileSync(numbers, before)
    for (let i = 0; i < 3; i += 1) await seen.look(61 * MINUTE)
    assert.ok(unread(seen))
    assert.deepEqual(says(seen), [TAKEN])
    // What is lost stays lost when the file goes once more.
    lose(path.join(folder, 'ikarus-github-look.json'))
    await seen.look(61 * MINUTE)
    await seen.look(61 * MINUTE)
    assert.ok(unread(seen))
    assert.deepEqual(says(seen), [TAKEN], 'and is not said again')
    assert.equal(fs.statSync(numbers).mode & 0o077, 0)
  })
}

test('the very first rule hears what comes in its first minute, and an old one brings up nothing at the first look', async () => {
  const fresh = automation([rule('comment')], { id: 'fresh', updatedAt: START + 5000 })
  const old = automation([rule('comment')], { id: 'old', updatedAt: START - 30 * 24 * 60 * MINUTE })
  const seen = look([fresh, old])
  seen.world.comment(START - 10 * MINUTE)
  const one = seen.world.comment(START + 20_000)
  await seen.look()
  await seen.look()
  assert.deepEqual(seen.rows.map((row) => `${row.automationId} ${row.outcome} ${row.url}`), [`fresh would start ${one.html_url}`])
})

test('the first rule after weeks without one asks for no old news', async () => {
  const one = automation([rule('pr_merged')])
  const seen = look([one])
  await seen.look()
  one.on = []
  await seen.look()
  for (let i = 0; i < 50; i += 1) seen.world.merge(seen.world.pull(seen.now + i * 60 * MINUTE), seen.now + i * 60 * MINUTE + 1000)
  seen.now += 21 * 24 * 60 * MINUTE
  seen.world.calls.length = 0
  for (const made of [one, automation([rule('pr_merged')], { id: 'another' })]) {
    Object.assign(made, { on: [rule('pr_merged')], updatedAt: seen.now + 1000 })
    seen.automations = [made]
    await seen.look()
  }
  assert.deepEqual(seen.rows, [])
  assert.ok(seen.world.calls.length < 8, `${seen.world.calls.length} questions`)
})

test('an own account without a number is named once and not silent', async () => {
  const seen = look([automation([rule('comment')])])
  const { answer } = seen.world
  seen.world.answer = (path) => (path === 'user' ? { login: 'owner' } : answer(path))
  for (let i = 0; i < 4; i += 1) await seen.look(10 * MINUTE)
  assert.deepEqual(says(seen), ['look not read: GitHub named no number of the own account'])
})

test('no text of anybody reaches the list through an answer that cannot be read', async () => {
  const world = gitHub()
  const { run } = world
  world.run = async (words) => (words[4].includes('comments') ? 'HTTP/2.0 200 OK\r\nEtag: "1"\r\n\r\nPlease look at my secret' : run(words))
  const seen = look([automation([rule('comment')])], world)
  await seen.look()
  await seen.look()
  assert.deepEqual(says(seen), ['look not read: GitHub gave an answer that Ikarus cannot read'])
})

test('while the last look cannot be saved each piece of news stands on the list once', async () => {
  const seen = look([automation([rule('comment')])])
  await seen.look()
  const saved = structuredClone(seen.state)
  let full = true
  seen.files = {
    readState: () => structuredClone(saved),
    writeState: (state) => {
      if (full) throw new Error('no space left')
      Object.assign(saved, structuredClone(state))
    }
  }
  const all = []
  for (let i = 0; i < 4; i += 1) {
    all.push(seen.world.comment(seen.now + 1000).html_url)
    await assert.rejects(seen.look(), /no space left/)
  }
  full = false
  await seen.look()
  seen.restart()
  await seen.look()
  assert.deepEqual(seen.rows.map((row) => row.url), all)
})

test('a line that was cut off takes no other line with it', async (t) => {
  const { heardFiles } = await import('../own/src/main/ikarus/heard-files.ts')
  const folder = fs.mkdtempSync(path.join(process.env.TMPDIR ?? tmpdir(), 'heard-'))
  t.after(() => fs.rmSync(folder, { recursive: true }))
  const list = path.join(folder, 'ikarus-heard.jsonl')
  fs.writeFileSync(list, '{"at":1}\n{"at":2,"ki')
  const { note } = heardFiles(folder)
  note({ at: 3, kind: 'look', outcome: 'read again' })
  note({ at: 4, kind: 'look', outcome: 'read again' })
  const lines = readFileSync(list, 'utf8').split('\n')
  assert.deepEqual([lines.length, JSON.parse(lines[2]).at, JSON.parse(lines[3]).at, lines[4]], [5, 3, 4, ''])
})

for (const [what, more] of [['a time', { created_at: 'no time' }], ['a number', { id: undefined }], ['anything', null]]) {
  test(`an entry without ${what} is named once and holds up no other one`, async () => {
    const seen = look([automation([rule('issue_opened')])])
    await seen.look()
    const { answer } = seen.world
    let odd = true
    // It stands at the end of a full page, where the look decides whether to read on.
    for (let i = 0; i < 99; i += 1) seen.world.issue(seen.now + 30_000 + i * 100)
    const older = seen.world.issue(seen.now + 1000)
    seen.world.answer = (path) => {
      const list = answer(path)
      if (!odd || !path.includes('issues?')) return list
      const all = answer(path.replace(/&page=\d+/, ''))
      return path.includes('&page=2') ? [older] : path.includes('&page=') ? [] : [...all.slice(0, 99), more && { ...older, ...more }]
    }
    for (let i = 0; i < 3; i += 1) await seen.look()
    assert.equal(seen.starts().length, 100)
    assert.ok(seen.starts().some((row) => row.url === older.html_url))
    assert.deepEqual(says(seen).filter((line) => !line.endsWith('would start')), ['look not read: an entry of GitHub has no valid time or number'])
    odd = false
    await seen.look()
    odd = true
    await seen.look()
    assert.equal(seen.rows.length, 102, 'a new one is named again')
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

test('an entry without a time does not stop the place in the list', async () => {
  const seen = look([automation([rule('issue_opened')])])
  await seen.look()
  seen.world.issue(seen.now, { created_at: 'no time' })
  const later = seen.world.issue(seen.now + 30 * MINUTE)
  await seen.look(40 * MINUTE)
  const last = seen.world.issue(seen.now + 1000)
  for (let i = 0; i < 3; i += 1) await seen.look(50 * MINUTE)
  assert.deepEqual(seen.rows.flatMap((row) => row.url ?? []), [later.html_url, last.html_url])
  const [read] = Object.values(seen.state.places).flatMap((one) => Object.values(one)).map((one) => one.read.issue_opened)
  assert.equal(read, Math.floor(seen.now / 1000) * 1000)
})

test('an answer without a mark takes the place of the one before it', async () => {
  const answers = ['HTTP/2.0 200 OK\r\nEtag: "1"\r\n\r\n[1]', 'HTTP/2.0 200 OK\r\n\r\n[2]', 'HTTP/2.0 200 OK\r\n\r\n[3]']
  const asked = []
  const questions = new GitHubQuestions(async (words) => asked.push(words.join(' ')) && answers.shift())
  for (let i = 0; i < 3; i += 1) await questions.ask('repositories/77/issues?page=1')
  assert.deepEqual(asked.map((words) => /if-none-match/i.test(words)), [false, true, false])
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

test('a busy hour of ten bots in ten projects stays far below the 5000 questions that GitHub allows', async (t) => {
  const projects = Array.from({ length: 10 }, (_, n) => Object.assign(gitHub(), { number: 100 + n, id: (n + 1) * 1e6 }))
  const world = projects[0]
  const answer = projects.map((one) => one.answer)
  world.answer = (path) => {
    const [, number, rest = ''] = /^repositories\/(\d+)(.*)$/.exec(path) ?? []
    return number ? (rest ? answer[number - 100](`repositories/77${rest}`) : { id: Number(number), full_name: `acme/tool-${number}` }) : answer[0](path)
  }
  const places = projects.map((one) => `github:900:${one.number}`)
  const seen = look(Array.from({ length: 10 }, (_, n) => automation(Object.keys(KINDS).map((kind) => rule(kind, { in: places })), { id: `bot-${n}` })), world)
  await seen.look()
  const before = { asked: seen.questions.asked, paid: seen.questions.paid }
  for (let minute = 0; minute < 60; minute += 1) {
    for (const [n, one] of projects.entries()) {
      const at = seen.now + 1000
      if ((minute + n) % 6 === 0) one.comment(at)
      if ((minute + n) % 20 === 0) one.issue(at)
      if ((minute + n) % 30 === 0) one.merge(one.pull(at), at + 1000)
    }
    await seen.look()
  }
  const hour = { asked: seen.questions.asked - before.asked, paid: seen.questions.paid - before.paid }
  t.diagnostic(`ten bots, ten projects, one busy hour: ${hour.asked} asked, ${hour.paid} counted, ${seen.starts().length} starts`)
  assert.ok(hour.paid < 1000, `${hour.paid} counted`)
  assert.equal(new Set(seen.starts().map((row) => `${row.automationId} ${row.key} ${row.url}`)).size, seen.starts().length)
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
  let stops = 0
  let quit = () => {}
  const start = () => {
    quit()
    const service = { onTick: () => (others += 1), stop: () => (stops += 1) }
    hearGitHub(service, { listAutomations: () => automations }, {})
    quit = () => service.stop()
    return async () => {
      await new Promise((done) => setTimeout(done))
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
  for (const other of ['{"rules": null, "projects": {}, "heard": {}}', '[]', 'null', '{"rules": {}, "projects": {}, "heard": {}, "looked": "x"}', '{"rules": {}, "projects": {}, "heard": []}', '{"rules": {}, "projects": {}, "heard": {"77 issues": 1}}', '{"rules": {}, "projects": {}, "heard": {}, "looked": null}']) {
    const before = rows().length
    fs.writeFileSync(state, other)
    await tick()
    assert.deepEqual([rows().length, rows().at(-1).outcome], [before + 1, 'missed'], other)
  }
  assert.equal(fs.statSync(list).mode & 0o077, 0)
  assert.equal(stops, 1, 'the stop of the app goes on')
})

for (const [name, file, skip] of [['a made-up lock', null, false], ['the lock of Orca', REAL_LOCK, !REAL_LOCK && 'needs IKARUS_TREE with zod']]) {
  test(`of two programs on one data folder only one looks, and the other one takes over: ${name}`, { skip }, async (t) => {
    const { hearGitHub } = await import('../own/src/main/ikarus/hear-github-runtime.ts')
    const folder = fs.mkdtempSync(path.join(process.env.TMPDIR ?? tmpdir(), 'heard-'))
    t.after(() => fs.rmSync(folder, { recursive: true }))
    t.mock.method(console, 'warn', () => {})
    const before = globalThis.madeUpLock
    if (file) globalThis.madeUpLock = (await import(pathToFileURL(path.join(TREE, file)).href)).acquireOrcadInstanceLock
    t.after(() => (globalThis.madeUpLock = before))
    const world = gitHub()
    globalThis.madeUpFolder = folder
    globalThis.madeUpGh = async (words) => ({ stdout: await world.run(words), stderr: '' })
    const now = Date.now()
    const automations = [automation([rule('comment')], { createdAt: now, updatedAt: now })]
    const program = () => {
      const service = { onTick: null, stop: () => {} }
      hearGitHub(service, { listAutomations: () => automations }, {})
      return service
    }
    const window = program()
    const server = program()
    t.after(() => (window.stop(), server.stop()))
    const minute = async (...services) => {
      for (const one of services) one.onTick()
      await new Promise((done) => setTimeout(done, 60))
    }
    const asked = () => world.calls.splice(0).filter((words) => words[4].includes('issues/comments')).length
    await minute(window, server)
    asked()
    const one = world.comment(Date.now() + 5)
    await minute(server, window)
    await minute(server, window)
    assert.equal(asked(), 2, 'one question in each of the two minutes')
    const rows = () => readFileSync(path.join(folder, 'ikarus-heard.jsonl'), 'utf8').trim().split('\n').map((line) => JSON.parse(line))
    const heard = () => rows().flatMap((row) => row.key ?? [])
    assert.deepEqual(heard(), [`comment:${one.id}`])
    assert.deepEqual(rows().filter((row) => row.kind === 'look').map((row) => `${row.outcome}: ${row.reason}`), ['not read: another program looks for this data folder, or its lock cannot be read'])
    // The first one stops, and the second one goes on where it ended.
    const two = world.comment(Date.now() + 5)
    window.stop()
    await new Promise((done) => setTimeout(done, 20))
    await minute(server)
    await minute(server)
    assert.equal(asked(), 2)
    assert.deepEqual(heard(), [`comment:${one.id}`, `comment:${two.id}`])
    assert.equal(rows().at(-2).outcome, 'read again')
  })
}
