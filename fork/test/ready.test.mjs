// What the app says about each program of this computer: node --test fork/test/ready.test.mjs
// The command reads the same list of made-up programs in crates/slop/tests/setup/ready.rs.
import assert from 'node:assert/strict'
import { execFile } from 'node:child_process'
import fs from 'node:fs'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import { tmpdir } from 'node:os'
import path from 'node:path'
import test from 'node:test'
import { fileURLToPath, pathToFileURL } from 'node:url'

const fork = path.dirname(path.dirname(fileURLToPath(import.meta.url)))
const { cases } = JSON.parse(fs.readFileSync(path.join(fork, 'test/ready-cases.json'), 'utf8'))
const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const { programs } = JSON.parse(fs.readFileSync(path.join(fork, 'own/src/shared/ikarus/programs.json'), 'utf8'))
/** Stands for the settings of a company, which no test may write at their real place. */
const door = path.join(tmpdir(), `ikarus-door-${process.pid}`)
test.after(() => fs.rmSync(door, { force: true }))
/** What the files of the release take from others. Only the search and the start of a program do something here. */
const answers = (globalThis.answers = {})
const standIn = (names) => `data:text/javascript,${encodeURIComponent(names.map((name) => `export const ${name} = (...words) => globalThis.answers.${name}?.(...words)`).join('\n'))}`
registerHooks({
  resolve: (name, context, next) => {
    if (name === '../../shared/ikarus/programs.json') return { url: `data:text/javascript,${encodeURIComponent(`export default ${JSON.stringify({ programs: programs.map((one) => (one.doors ? { ...one, doors: [...one.doors, door] } : one)) })}`)}`, shortCircuit: true }
    if (!context.parentURL?.startsWith(pathToFileURL(tree).href) || /^(node|file|data):/.test(name)) return next(name, context)
    if (/(^|\/)ready(-here)?$/.test(name)) return next(pathToFileURL(path.join(tree, 'src/main/ikarus', `${path.basename(name)}.ts`)).href, context)
    const source = fs.readFileSync(fileURLToPath(context.parentURL), 'utf8')
    const list = [...source.matchAll(/import \{([^}]*)\} from '([^']+)'/g)].find((one) => one[2] === name)?.[1] ?? ''
    return next(standIn(list.split(',').map((one) => one.trim()).filter((one) => one && !one.startsWith('type '))), context)
  },
  load: (url, context, next) =>
    url.endsWith('.ts') ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(fs.readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) } : next(url, context)
})
const { readPrograms } = await import(pathToFileURL(path.join(fork, 'own/src/main/ikarus/ready.ts')).href)

const root = fs.mkdtempSync(path.join(tmpdir(), 'ikarus-ready-'))
test.after(() => fs.rmSync(root, { recursive: true }))
/** Runs a made-up program. null is the answer for one that is not there. */
const ask = (folder) => (program, args, { env, seconds }) =>
  new Promise((done) => {
    const file = path.join(folder, program)
    if (!fs.existsSync(file)) return done(null)
    execFile(file, args, { env: { PATH: '/usr/bin:/bin', NO_PROXY: 'example.invalid', ...env }, timeout: seconds * 1000 }, (error, stdout, stderr) =>
      done({ code: typeof error?.code === 'number' ? error.code : error ? null : 0, stdout, stderr }))
  })
const put = (folder, program, script) => script === null || fs.writeFileSync(path.join(folder, program), `#!/bin/sh\n${script}\n`, { mode: 0o755 })

test('each program that Ikarus knows is tried, and none is tried that it does not know', () => {
  assert.deepEqual([...new Set(cases.map((one) => one.program))].sort(), programs.map((one) => one.id).sort())
})

for (const [n, one] of cases.entries()) {
  test(`${one.program} ${one.what}: ${one.state}`, async () => {
    const folder = path.join(root, String(n))
    fs.mkdirSync(folder)
    put(folder, one.program, one.script)
    const all = await readPrograms(ask(folder))
    const { id, name, state, checked, ...more } = all.find((row) => row.id === one.program)
    assert.deepEqual({ state, checked }, { state: one.state, checked: one.checked })
    assert.ok(name && Object.keys(more).length === 0, 'the answer holds the name and the state and nothing that the program printed')
    assert.ok(all.every((row) => row.id === one.program || row.state === 'missing'))
  })
}

test('all programs are asked side by side, and one that hangs does not hold up the others', async () => {
  let running = 0
  let most = 0
  const answers = await readPrograms(async (program) => {
    most = Math.max(most, ++running)
    await new Promise((done) => setTimeout(done, 50))
    running--
    return program === 'claude' ? { code: null, stdout: '{"loggedIn":true}', stderr: '' } : null
  })
  assert.equal(most, programs.length)
  assert.equal(answers.find((row) => row.id === 'claude').state, 'no-answer')
})

test('the window and another computer get the state when they ask for it, and no program starts when they do not', async () => {
  const folder = path.join(root, 'app')
  fs.mkdirSync(folder)
  put(folder, 'claude', `echo '{"loggedIn":true}'`)
  put(folder, 'codex', `echo 'Not logged in' >&2; exit 1`)
  const started = []
  const handlers = {}
  Object.assign(answers, {
    defineMethod: (method) => method,
    runPreflightCheck: async () => ({ git: { installed: true } }),
    deferRefusedPreflight: (act) => act(),
    getSystemCliInstallDirectories: () => [folder],
    withConfiguredProxyEnv: (env) => env,
    listLocalCommandPaths: async (program, { env }) => env.PATH.split(':').slice(-1).map((place) => path.join(place, program)).filter((file) => fs.existsSync(file)),
    runProcess: async ({ program, args, env, timeoutMs }) => {
      started.push(path.basename(program))
      assert.ok(timeoutMs > 0 && timeoutMs <= 15000)
      return { ...(await ask(folder)(path.basename(program), args, { env, seconds: timeoutMs / 1000 })), timedOut: false }
    }
  })
  const load = (file) => import(pathToFileURL(path.join(tree, 'src', file)).href)
  const { PREFLIGHT_METHODS } = await load('main/runtime/rpc/methods/preflight/preflight.ts')
  const { registerPreflightHandlers } = await load('main/ipc/preflight/preflight.ts')
  registerPreflightHandlers(undefined, { handle: (name, handler) => (handlers[name] = handler) })
  const computer = (params) => PREFLIGHT_METHODS.find((method) => method.name === 'preflight.check').handler(params)
  const window = (params) => handlers['preflight:check'](null, params)
  for (const question of [computer, window]) {
    started.length = 0
    assert.deepEqual(await question({}), { git: { installed: true } })
    assert.deepEqual(started, [])
    const [one, two] = await Promise.all([question({ programs: true }), question({ programs: true })])
    assert.deepEqual(one, two)
    assert.deepEqual(one.git, { installed: true })
    assert.deepEqual(one.programs.map(({ id, state }) => [id, state]), [['claude', 'ready'], ['codex', 'signed-out'], ...['agy', 'opencode', 'gh', 'glab'].map((id) => [id, 'missing'])])
    assert.deepEqual(started.sort(), ['claude', 'codex'], 'two who ask at the same time share one round')
  }
  fs.writeFileSync(door, '{}')
  started.length = 0
  assert.equal((await window({ programs: true })).programs[0].state, 'no-answer')
  assert.deepEqual(started, ['codex'], 'a program with an open door is not asked')
})

test('the question of another computer may hold the wish for the programs', () => {
  const text = fs.readFileSync(path.join(tree, 'src/shared/rpc-contract/preflight/preflight-params.ts'), 'utf8')
  assert.match(text.match(/export const PreflightCheck = [\s\S]*?\n\)/)[0], /programs: z\.boolean\(\)\.optional\(\)/, 'the release drops a word that it does not know')
})
