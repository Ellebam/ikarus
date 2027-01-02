// Who may reach the board through the app: IKARUS_TREE=<changed release> node --test fork/test/board-window.test.mjs
// Also what a link may do: it hands over a number and nothing else.
// host/ikarus/app-board.test.mjs holds the answers themselves against the real board program.
import assert from 'node:assert/strict'
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import path from 'node:path'
import test from 'node:test'
import { pathToFileURL } from 'node:url'

const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const at = (file) => pathToFileURL(path.join(tree, file)).href
const electron = (globalThis.electron = { handlers: {}, shown: {}, sent: [], heard: {} })
const ELECTRON = `data:text/javascript,${encodeURIComponent(`
  export const ipcMain = { handle: (name, work) => { electron.handlers[name] = work } }
  export const ipcRenderer = { invoke: (...words) => { electron.sent.push(words) }, on: (name, work) => { electron.heard[name] = work } }
  export const contextBridge = { exposeInMainWorld: (name, value) => { electron.shown[name] = value } }
  export const BrowserWindow = {}
`)}`
registerHooks({
  resolve: (name, context, next) => {
    if (name === 'electron') return { url: ELECTRON, shortCircuit: true }
    if (name.startsWith('#shared/')) return next(at(`src/shared/${name.slice(8)}.ts`), context)
    return next(context.parentURL?.endsWith('.ts') && name.startsWith('.') ? `${name}.ts` : name, context)
  },
  load: (url, context, next) =>
    url.endsWith('.ts')
      ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) }
      : next(url, context)
})
const CHANNELS = ['ikarus:board:answer', 'ikarus:board:page', 'ikarus:board:picture', 'ikarus:board:questions', 'ikarus:question:take']
const read = (file) => readFileSync(path.join(tree, file), 'utf8')

test('only the main page of a window of the app reaches the board', async () => {
  const { registerBoardCalls } = await import(at('src/main/ikarus/board-calls.ts'))
  const { registerAppWindow } = await import(at('src/main/window/app-window-registry.ts'))
  registerBoardCalls()
  assert.deepEqual(Object.keys(electron.handlers).sort(), CHANNELS)
  let count = 0
  const page = ({ kind, type = 'window', destroyed = false, url = 'file:///app/index.html' }) => {
    const sender = { id: ++count, mainFrame: {}, isDestroyed: () => destroyed, getType: () => type, getURL: () => url, once: () => {}, on: () => {} }
    if (kind) registerAppWindow({ webContents: sender, isDestroyed: () => destroyed, once: () => {}, on: () => {} }, { kind, restore: 'none' })
    return sender
  }
  const call = (name, sender, frame = sender.mainFrame) => electron.handlers[name]({ sender, senderFrame: frame }, 1, { choice: 1 })
  const main = page({ kind: 'main' })
  assert.equal(await call('ikarus:board:answer', main), 'gone', 'the main window comes through, and no question is known yet')
  const others = {
    'a page inside the window': [main, {}],
    'a page that is gone': [main, null],
    'a small side window': [page({ kind: 'dashboard' })],
    'a page of the browser or of a plugin': [page({ type: 'webview' })],
    'a window that nobody registered': [page({})],
    'a closed window': [page({ kind: 'workspace', destroyed: true })]
  }
  for (const [who, [sender, ...frame]] of Object.entries(others)) {
    for (const name of CHANNELS) assert.throws(() => call(name, sender, ...frame), /Only the window of Ikarus/, `${who}, ${name}`)
  }
})

test('a page sees these six calls and nothing else', async () => {
  await import(at('src/preload/api/ikarus/bridge.ts'))
  assert.deepEqual(Object.keys(electron.shown), ['ikarus'])
  assert.deepEqual(Object.keys(electron.shown.ikarus), ['board', 'links'])
  const { board, links } = electron.shown.ikarus
  assert.deepEqual(Object.keys(board).sort(), ['answer', 'questions'])
  board.questions()
  board.answer(7, { choice: 1 }, 'more')
  assert.deepEqual(Object.keys(links).sort(), ['boardPage', 'onArrive', 'picture', 'take'])
  links.take('more')
  links.boardPage('more')
  links.picture(7, 2, 'more')
  let rings = 0
  links.onArrive((...words) => { rings += 1; assert.deepEqual(words, [], 'the sign carries nothing') })
  electron.heard['ikarus:question:arrived']({}, 7, 'more')
  assert.equal(rings, 1)
  assert.deepEqual(electron.sent, [['ikarus:board:questions'], ['ikarus:board:answer', 7, { choice: 1 }], ['ikarus:question:take'], ['ikarus:board:page'], ['ikarus:board:picture', 7, 2]])
})

test('a link hands over one number once, and no other form of it counts', async () => {
  const { isQuestionLink, takeQuestionLinks } = await import(at('src/main/ikarus/question-link.ts'))
  const { registerAppWindow } = await import(at('src/main/window/app-window-registry.ts'))
  const sender = { id: 900, mainFrame: {}, isDestroyed: () => false, getType: () => 'window', getURL: () => 'file:///app/index.html', once: () => {}, on: () => {} }
  registerAppWindow({ webContents: sender, isDestroyed: () => false, once: () => {}, on: () => {} }, { kind: 'main', restore: 'none' })
  const take = () => electron.handlers['ikarus:question:take']({ sender, senderFrame: sender.mainFrame })
  const told = []
  // Linux and Windows hand the link over among the words that start the program.
  const start = (text) => ['/opt/ikarus', '--no-sandbox', text]
  const link = (text) => takeQuestionLinks(start(text), (...words) => told.push(words))
  for (const bad of ['', 'ikarus://question/', 'ikarus://question/0', 'ikarus://question/07', 'ikarus://question/7/', 'ikarus://question/7?choice=1', 'ikarus://question/7#a', 'ikarus://question/7/answer', 'ikarus://question/1234567890', 'ikarus://question/-7', 'ikarus://question/7%20', 'ikarus://question/٧', 'ikarus://answer/7', 'IKARUS://question/7 ', 'https://question/7', 'orca://question/7', 'ikarus://question/7\n']) {
    link(bad)
    assert.equal(isQuestionLink(bad), false, JSON.stringify(bad))
    assert.equal(take(), null, JSON.stringify(bad))
  }
  assert.deepEqual(told, [])
  assert.equal(isQuestionLink('ikarus://question/7'), true)
  link('ikarus://question/7')
  link('ikarus://question/8')
  takeQuestionLinks(['/opt/ikarus'], (...words) => told.push(words))
  assert.deepEqual(told, [['ikarus:question:arrived'], ['ikarus:question:arrived']], 'the sign carries no number')
  assert.equal(take(), 8, 'the newest counts')
  assert.equal(take(), null, 'and only once')
  takeQuestionLinks(start('ikarus://question/9'))
  assert.equal(take(), 9, 'the link that starts the app waits for its window')
})

test('the start of the app registers the calls, and no other part knows them', () => {
  assert.match(read('src/main/startup/main-process-ipc-bootstrap.ts'), /^export function registerMainProcessIpcHandlers\(\): void \{\n\s+registerBoardCalls\(\)$/m)
  assert.match(read('src/preload/index.ts'), /^import '\.\/api\/ikarus\/bridge'$/m)
  const users = []
  const look = (folder) => {
    for (const entry of readdirSync(path.join(tree, folder), { withFileTypes: true })) {
      const inner = `${folder}/${entry.name}`
      if (entry.isDirectory()) { if (entry.name !== 'node_modules') look(inner) }
      else if (/\.[cm]?[jt]sx?$/.test(entry.name) && /ikarus:board:|ikarus\/board|['"]\.\/board(-calls)?['"]/.test(read(inner))) users.push(inner)
    }
  }
  for (const folder of ['src', 'mobile', 'packages'].filter((one) => existsSync(path.join(tree, one)))) look(folder)
  // The server for paired computers and phones, the command and the relay are not among them. The app on the phone has a board
  // screen of its own, and fork/phone/test/board.test.mjs holds that no page of a computer gets to it.
  const phone = ['mobile/app/ikarus/board.tsx', 'mobile/ikarus/board-form.ts', 'mobile/ikarus/board-question.tsx', 'mobile/ikarus/board-row.ts', 'mobile/src/settings/mobile-settings-menu-items.ts']
  assert.deepEqual(users.filter((file) => !file.startsWith('src/renderer/src/')).sort(), [...phone, 'src/main/ikarus/board-calls.ts', 'src/main/ikarus/board-picture.ts', 'src/main/ikarus/board.ts', 'src/main/startup/main-process-ipc-bootstrap.ts', 'src/preload/api/ikarus/bridge.ts'])
})

test('each system brings its link to the same place, and nothing activates the app twice', () => {
  const text = read('src/main/index.ts')
  const between = (start, end) => text.slice(text.indexOf(start), text.indexOf(end, text.indexOf(start)))
  // macOS, a running app on Linux and Windows, and the first start there.
  const mac = between("app.on('open-url'", "app.on('open-file'")
  assert.match(mac, /if \(!state\.deepLinks\.accepts\(url\) && !isRoutedOrcaDeepLink\(url\) && !isQuestionLink\(url\)\) \{\n\s+return/)
  assert.equal(mac.split('requestDesktopActivation(').length, 2)
  const running = between('function requestDesktopActivation(', '\n}\n')
  const taken = running.indexOf('takeQuestionLinks(argv, sendToMainWindow)')
  assert.ok(taken > 0 && taken < running.indexOf("launchKind === 'background'"), 'before the first way out that depends on the start')
  assert.match(text, /^  state\.deepLinks\.capture\(process\.argv\)\n  takeQuestionLinks\(process\.argv\)$/m)
})
