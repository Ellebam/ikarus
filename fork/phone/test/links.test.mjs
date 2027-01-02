// No page of the app leads to the makers of Orca, apart from the thanks. Reads the sources of the release and runs the menu.
import assert from 'node:assert/strict'
import { globSync, readFileSync } from 'node:fs'
import { stripTypeScriptTypes } from 'node:module'
import path from 'node:path'
import test from 'node:test'
import { release, tree } from './release.mjs'

const skip = { skip: tree ? false : 'needs IKARUS_TREE' }
const ADDRESS = /https?:\/\/[\w.-]*(?:orca\.dev|stably\.ai)|github\.com\/(?:repos\/)?stablyai|x\.com\/orca|com\.stably|id6766130217|id=dev\.orca/i
// The thanks, and files of the release that the app does not load any more.
const MAY = ['ikarus/about-screen.tsx', 'src/settings/about-screen.tsx', 'src/pairing/pairing-scan-error-message.ts']

test('no file of the app holds an address of the makers', skip, () => {
  const mobile = path.join(tree, 'mobile')
  const files = globSync('{app,src,ikarus}/**/*.{ts,tsx}', { cwd: mobile }).filter((file) => !/\.test\.|test-fakes|\.web\.tsx?$/.test(file))
  assert.ok(files.length > 1000, 'the sources are there')
  const code = (file) => readFileSync(path.join(mobile, file), 'utf8').replace(/^\s*(?:\/\/|\/?\*).*$/gm, '')
  const found = files.filter((file) => ADDRESS.test(code(file)))
  assert.deepEqual(found.filter((file) => !MAY.includes(file)), ['src/app-update/app-update-runtime.ts'], 'only the check for their old Android app')
  for (const gone of MAY.slice(1)) {
    const name = path.basename(gone).replace(/\.tsx?$/, '')
    assert.deepEqual(files.filter((file) => new RegExp(`from '(?:\\.\\.?/)(?:src/|settings/|pairing/)*${name}'`).test(code(file))), [], `nobody loads ${gone}`)
  }
})
test('privacy opens our page and support our list', skip, async () => {
  const names = ['Bell', 'Globe', 'Info', 'LifeBuoy', 'ListChecks', 'MessageSquare', 'Mic', 'MonitorSmartphone', 'Shield', 'SunMoon', 'Terminal', 'Wrench']
  const { mobileSettingsMenuGroups } = await release('prod', { 'lucide-react-native': `export const ${names.map((name) => `${name} = 0`).join(', ')}` })('src/settings/mobile-settings-menu-items.ts')
  const went = []
  const rows = mobileSettingsMenuGroups({ push: (to) => went.push(to), openExternal: (to) => went.push(to), t: (_, text) => text }).flat()
  for (const id of ['privacyPolicy', 'support']) rows.find((row) => row.id === id).onPress()
  assert.deepEqual(went, ['/ikarus/privacy', 'https://github.com/Ellebam/ikarus/issues'])
  assert.equal(rows.find((row) => row.id === 'privacyPolicy').external, false)
})
test('a computer is never told to install a release of the makers', skip, async () => {
  const asked = []
  globalThis.fetch = async (to) => (asked.push(String(to)), { ok: true, json: async () => ({ tag_name: 'v9.9.9' }) })
  const { checkHostUpdater } = await release('prod', {
    './host-orca-update-operations': `export const updaterCheck = { request: async () => { throw new Error('remote_update_manual_required') }, interpret: (x) => x }`
  })('src/host-screen/identity/updates/host-orca-update-check.ts')
  await assert.rejects(checkHostUpdater({}), /remote_update_manual_required/)
  assert.deepEqual(asked, [])
})
test('a computer that is too old is updated without a page of the makers', skip, async () => {
  const { describeRuntimeCompatBlock } = await release('prod')('../src/shared/remote-runtime/protocol/protocol-compat.ts')
  const text = describeRuntimeCompatBlock({ kind: 'blocked', reason: 'server-too-old' }, 'harbour')
  assert.match(text, /newer Ikarus on harbour\. Update Ikarus on that computer/)
  assert.doesNotMatch(text, /orca\.dev/)
})
test('the account page of the makers is gone and nobody else loads it', skip, () => {
  const mobile = path.join(tree, 'mobile')
  const files = globSync('{app,src,ikarus}/**/*.{ts,tsx}', { cwd: mobile }).filter((file) => !/\.test\./.test(file))
  assert.deepEqual(files.filter((file) => /\/AccountScreen'/.test(readFileSync(path.join(mobile, file), 'utf8'))), [])
  assert.match(readFileSync(path.join(mobile, 'ikarus/no-account.tsx'), 'utf8'), /<Redirect href="\/" \/>/)
})
test('our own pages have one title bar', skip, () => {
  const pages = globSync('mobile/app/ikarus/*.tsx', { cwd: tree })
  assert.ok(pages.length >= 2, 'the pages are there')
  for (const page of pages) assert.match(readFileSync(path.join(tree, page), 'utf8'), /<Stack\.Screen options=\{\{ headerShown: false \}\} \/>/, page)
})
test('no agent asks Google for its sign', skip, () => {
  const icons = readFileSync(path.join(tree, 'mobile/src/components/icons/MobileAgentIcon.tsx'), 'utf8')
  assert.doesNotMatch(icons, /<FaviconIcon\b/)
  assert.match(icons, /agent\?\.faviconDomain\) \{\s+return <AgentLetterIcon letter=\{\(explicitLabel \?\? agent\.label\)/)
})
test('no language offers the relay or an account of the makers to reach a computer', skip, async () => {
  const code = (file) => readFileSync(path.join(tree, 'mobile', file), 'utf8')
  const plain = stripTypeScriptTypes(code('src/diagnostics/troubleshoot-common-issues.tsx')).replace(/^import .*$/gm, 'const endpointPort = () => null')
  const { troubleshootCommonIssues } = await import(`data:text/javascript,${encodeURIComponent(plain)}`)
  const languages = globSync('mobile/src/i18n/locales/*.json', { cwd: tree })
  assert.equal(languages.length, 11)
  for (const language of languages) {
    const words = JSON.parse(readFileSync(path.join(tree, language), 'utf8'))
    const t = (key) => key.split('.').reduce((at, part) => at?.[part], words) ?? assert.fail(`${language} lacks ${key}`)
    const { steps } = troubleshootCommonIssues(t).find(({ id }) => id === 'wifi')
    assert.equal(new Set(steps).size, 4)
    assert.doesNotMatch(steps.join(), /Relay|Orca/, language)
    assert.match(t('home.screen.sameNetworkOnly'), /^[^.。]+[.。]$/, `${language}: one sentence, the second one offered an account`)
  }
  // The text beside the key is what a person reads when a catalog lacks it.
  for (const file of ['src/home/MobileHomeScreen.tsx', 'src/diagnostics/computer-check.ts', 'src/diagnostics/troubleshoot-common-issues.tsx']) {
    assert.doesNotMatch(code(file), /from anywhere|sign in to/, file)
  }
})
