// Opens one page of ours from a changed release in a browser without a window: IKARUS_TREE=<changed release with its packages>.
import { readFileSync } from 'node:fs'
import { mkdir } from 'node:fs/promises'
import { createRequire, registerHooks, stripTypeScriptTypes } from 'node:module'
import path from 'node:path'
import { pathToFileURL } from 'node:url'

export const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const ours = pathToFileURL(path.join(tree, 'src')).href
const isOurs = (url) => url?.startsWith(ours) && url.includes('/ikarus/')
registerHooks({
  resolve: (name, context, next) => next(isOurs(context.parentURL) && name.startsWith('.') ? `${name}.ts` : name, context),
  load: (url, context, next) =>
    isOurs(url) && url.endsWith('.ts')
      ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) }
      : next(url, context)
})
export const load = (file) => import(`${ours}/${file}`)

const packages = createRequire(path.join(tree, 'package.json'))
const THEMES = ['light', 'dark']
export const EACH = THEMES.flatMap((theme) => [390, 1440].map((width) => ({ theme, width })))

const LANES = [1, 2, 3, 4]
const NOTHING = { take: () => null, boardPage: () => null, picture: () => null }

/** Serves the examples of the pages and gives back a way to open one of them. `late` is a file that the app loads only at a click. */
export async function openPages(t, late) {
  process.chdir(tree)
  const browser = await packages('playwright-core').chromium.launch()
  t.after(() => browser.close())
  const { createServer } = await import(pathToFileURL(packages.resolve('vite')).href)
  // An error of the server quotes the source of Orca, and the log of a job is public.
  const logLevel = process.env.CI ? 'silent' : 'error'
  const server = await createServer({ configFile: path.join(tree, 'config/vite.fixtures.config.ts'), server: { host: '127.0.0.1', port: 0, hmr: false, watch: null }, logLevel })
  t.after(() => server.close())
  await server.listen()
  const base = `http://127.0.0.1:${server.httpServer.address().port}/fixtures.html`
  const ready = async (page, id) => {
    await page.waitForFunction(() => document.documentElement.dataset.fixtureState !== 'loading', undefined, { timeout: 90_000 })
    const fault = await page.evaluate(() => document.documentElement.dataset.fixtureError)
    if (fault) throw new Error(`${id}: ${fault}`)
  }
  const idle = []
  async function fresh(watch) {
    const page = await (await browser.newContext()).newPage()
    watch?.(page)
    page.setDefaultTimeout(10_000)
    const held = { page, bridge: NOTHING }
    for (const name of ['questions', 'answer', 'take', 'boardPage', 'picture']) await page.exposeFunction(`ours_${name}`, (...words) => held.bridge[name](...words))
    await page.addInitScript(() => {
      window.ikarus = {
        board: { questions: () => window.ours_questions(), answer: (...words) => window.ours_answer(...words) },
        links: { take: () => window.ours_take(), onArrive: (ring) => (window.ring = ring), boardPage: () => window.ours_boardPage(), picture: (...words) => window.ours_picture(...words) }
      }
    })
    await page.goto(`${base}?worker=1`, { timeout: 90_000 })
    await ready(page, 'the empty page')
    // On a slow machine that takes longer than a click may, so it is loaded here once.
    if (late) await page.waitForFunction((file) => import(file).then(() => true), late, { timeout: 90_000 })
    return held
  }
  // Loading a page keeps this process busy for seconds. A board that starts meanwhile would lose its connection, and a page at work would wait too long.
  for (const _ of LANES) idle.push(await fresh())
  /** Shows one example to the work. A page is used again for the next one, because loading it takes long. With `alone` it is a new one, watched from its first file. */
  return async ({ id, theme = 'light', width = 1440, query = {}, bridge = {}, alone }, work) => {
    const held = (alone ? null : idle.pop()) ?? (await fresh(alone))
    const { page } = held
    held.bridge = { ...NOTHING, ...bridge }
    await page.setViewportSize({ width, height: 900 })
    await page.evaluate(
      ([address, id, theme]) => {
        localStorage.clear()
        history.replaceState(null, '', address)
        return window.__orcaComponentFixtureHost.render(id, theme)
      },
      [`?${new URLSearchParams({ id, theme, ...query })}`, id, theme]
    )
    await ready(page, id)
    await work(page)
    if (alone) await page.context().close()
    else idle.push(held)
  }
}

/** What is cut off, covered or too small to tap. An empty list is good. */
export async function faultsOf(page) {
  return page.evaluate(() => {
    const faults = []
    const wide = document.documentElement.scrollWidth - document.documentElement.clientWidth
    if (wide > 0) faults.push(`the page is ${wide} pixels too wide`)
    for (const node of document.querySelectorAll('html, body, #root, #root *')) {
      const box = node.getBoundingClientRect()
      const name = (node.getAttribute('aria-label') ?? node.textContent ?? '').trim().slice(0, 40)
      if (!box.width || !box.height) continue
      const { overflowX, overflowY } = getComputedStyle(node)
      if (node.scrollHeight > node.clientHeight + 1 && ['hidden', 'clip'].includes(overflowY) && node.clientHeight > 1) faults.push(`cannot be scrolled: ${node.tagName} ${name}`)
      const scrolls = node.closest('[role=region]')
      if (!scrolls && (box.left < -0.5 || box.right > innerWidth + 0.5)) faults.push(`outside: ${node.tagName} ${name}`)
      if (node.scrollWidth > node.clientWidth + 1 && ['hidden', 'clip'].includes(overflowX) && node.clientWidth > 1) faults.push(`cut off: ${node.tagName} ${name}`)
      if (node.tagName !== 'BUTTON') continue
      const target = ['radio', 'checkbox'].includes(node.getAttribute('role')) ? node.closest('label') : node
      target.scrollIntoView({ block: 'center' })
      const { left, top, width, height } = target.getBoundingClientRect()
      if (width < 32 || height < 32) faults.push(`too small: ${name} ${Math.round(width)}x${Math.round(height)}`)
      const hit = document.elementFromPoint(left + width / 2, top + height / 2)
      if (!node.disabled && !target.contains(hit)) faults.push(`covered: ${name}`)
    }
    scrollTo(0, 0)
    return faults
  })
}

/** Keeps a picture of the whole page when IKARUS_PICTURES names a folder. */
export async function picture(page, name) {
  const folder = process.env.IKARUS_PICTURES
  if (!folder) return
  // The page scrolls inside the window, so the window grows until all of it shows.
  const { width, height } = page.viewportSize()
  const hidden = await page.evaluate(() => Math.max(0, ...[...document.querySelectorAll('#component-fixture-frame *')].map((node) => (getComputedStyle(node).overflowY === 'auto' ? node.scrollHeight - node.clientHeight : 0))))
  await page.setViewportSize({ width, height: height + hidden })
  await mkdir(folder, { recursive: true })
  await page.screenshot({ path: path.join(folder, `${name}.png`), fullPage: true })
  await page.setViewportSize({ width, height })
}

/** Runs the work for each item, four at a time. */
export async function inLanes(items, work) {
  const rest = [...items]
  await Promise.all(LANES.map(async () => {
    while (rest.length) await work(rest.shift())
  }))
}
