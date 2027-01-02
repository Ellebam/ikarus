// The Mac app sends nobody to a download of the makers: IKARUS_TREE=<changed release> node --test fork/test/links.test.mjs
import assert from 'node:assert/strict'
import { globSync, readFileSync } from 'node:fs'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import path from 'node:path'
import test from 'node:test'
import { pathToFileURL } from 'node:url'

const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const at = (file) => pathToFileURL(path.join(tree, file)).href
const read = (file) => readFileSync(path.join(tree, file), 'utf8')
const SAY = `data:text/javascript,${encodeURIComponent("export const translate = (_, text, words = {}) => text.replace(/{{(\\w+)}}/g, (all, word) => words[word] ?? all)")}`
registerHooks({
  resolve: (name, context, next) => {
    if (name === '@/i18n/i18n') return { url: SAY, shortCircuit: true }
    // This file needs packages of the release, and the sentence takes only the number from it.
    if (name.endsWith('/protocol-compat')) return { url: 'data:text/javascript,export const OLDEST_ACCEPTED_SERVER = "v1"', shortCircuit: true }
    if (name.startsWith('#shared/')) return next(at(`src/shared/${name.slice(8)}.ts`), context)
    return next(context.parentURL?.endsWith('.ts') && name.startsWith('.') ? `${name}.ts` : name, context)
  },
  load: (url, context, next) =>
    url.endsWith('.ts')
      ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) }
      : next(url, context)
})
const OURS = 'https://github.com/Ellebam/ikarus/releases'
const DOWNLOAD = /orca\.dev\/(?:download|docs\/android)|apps\.apple\.com|play\.google\.com\/store\/apps/
// The steps on the start page belong to the update of another computer, see issue 760.
const LATER = ['src/renderer/src/components/start-page/StartPageHostUpdateLine.tsx']

test('no file of the Mac app holds the address of a download of the makers', () => {
  const files = globSync('src/**/*.{ts,tsx,json}', { cwd: tree }).filter((file) => !/\.test\.|fixture|node_modules/.test(file))
  assert.ok(files.length > 1000, 'the sources are there')
  assert.deepEqual(files.filter((file) => DOWNLOAD.test(read(file)) && !LATER.includes(file)), [])
})

test('the button, the picture to scan and the guide of the phone page lead to our releases', async () => {
  const { ANDROID_INSTALL_GUIDE_URL, getInstallCopy } = await import(at('src/renderer/src/components/mobile/mobile-platform-copy.ts'))
  for (const platform of ['ios', 'android']) assert.equal(getInstallCopy(platform).url, OURS)
  assert.equal(ANDROID_INSTALL_GUIDE_URL, OURS)
  assert.match(read('src/renderer/src/components/mobile/MobileHero.tsx'), /onClick=\{onOpenInstallUrl\}>\s+\{t\('auto\.components\.UpdateCard\.c9ff9b9ec2', 'Check official releases'\)\}/)
  assert.match(read('src/renderer/src/components/mobile/MobileAndroidInstallHelp.tsx'), /<Button\s+type="button"\s+hidden\s/)
})

test('the phone page says that our app is not out yet', () => {
  assert.match(read('src/renderer/src/components/mobile/MobileHero.tsx'), /'Download the app\.'\)\}\s+<span [^>]+>\s+\{t\('settings\.bots\.skills\.notYet', 'Not available yet'\)\}/)
})

test('the settings do not offer an app in a store', () => {
  assert.match(read('src/renderer/src/components/settings/mobile/MobileSettingsPane.tsx'), /<p hidden>\s+\{t\(\s+'auto\.components\.settings\.MobileSettingsPane\.installIntro'/)
})

test('a computer that is too old is updated without a page of the makers, in each language', async () => {
  const { describeServerTooOld } = await import(at('src/renderer/src/runtime/hosts/display/runtime-host-copy.ts'))
  const said = describeServerTooOld('harbour')
  assert.match(said, /^This app needs a newer \w+ on harbour\. Update \w+ on that computer and restart it\./)
  const folder = 'src/renderer/src/i18n/locales'
  const languages = globSync('*.json', { cwd: path.join(tree, folder) })
  assert.equal(languages.length, 11)
  const sentences = languages.map((file) => JSON.parse(read(`${folder}/${file}`)).runtime.compat.serverTooOld)
  for (const text of sentences) assert.match(text, /^(?!.*(?:https?:|\.dev|\{\{version\}\})).*\{\{host\}\}/)
  assert.equal(new Set(sentences).size, 11, 'each language has its own sentence')
  assert.equal(sentences[languages.indexOf('en.json')].replace('{{host}}', 'harbour'), said)
})
