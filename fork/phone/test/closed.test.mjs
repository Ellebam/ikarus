// What the makers of Orca keep a hand on stays closed: the pages they sign, notices and the look for updates.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import path from 'node:path'
import test from 'node:test'
import { release, tree } from './release.mjs'

const skip = { skip: tree ? false : 'needs IKARUS_TREE' }

test('no page is trusted because the makers signed it, nor because of a key from the build', skip, async () => {
  const nacl = createRequire(path.join(tree, 'mobile/package.json'))('tweetnacl')
  const key = nacl.sign.keyPair()
  const base64 = (bytes) => Buffer.from(bytes).toString('base64')
  // The app takes this key from the settings of a build, so it has to be there before the code is read.
  process.env.EXPO_PUBLIC_ORCA_PAGE_TEST_KEY = base64(key.publicKey)
  const open = release('prod')
  const { isPageKeyTrusted, isPageSigned } = await open('src/mobile-web-shell/app-page/page-signature.ts')
  const { MOBILE_WEB_PAGE_STATEMENT_VERSION: version, mobileWebPageStatement } = await open('../src/shared/mobile-web-bundle/page-statement.ts')
  const page = { schemaVersion: 1, desktopVersion: '9.9.9', entrypoint: 'index.html', assets: [], routes: [], app: { assets: [], routes: [] } }
  const signature = base64(nacl.sign.detached(new TextEncoder().encode(mobileWebPageStatement(page)), key.secretKey))
  const signed = (keyId) => ({ ...page, signatures: [{ keyId, version, signature }] })
  assert.equal(isPageSigned(signed('test'), [{ id: 'test', publicKey: base64(key.publicKey) }]), true, 'the made-up signature is a right one')
  assert.equal(isPageSigned(signed('test')), false)
  for (const id of ['orca-2026', 'test']) assert.equal(isPageKeyTrusted(signed(id)), false, id)
})
test('the phone asks for no notices and gives no computer its address for them', skip, async () => {
  globalThis.asked = []
  const open = release('prod', {
    'expo-notifications': `
      const raw = { type: 'ios', data: 'made-up' }
      export const getDevicePushTokenAsync = async () => (asked.push('address'), raw)
      export const addPushTokenListener = (tell) => (tell(raw), { remove() {} })
      export const registerTaskAsync = async () => asked.push('task')`,
    'expo-task-manager': 'export const isAvailableAsync = async () => true; export const defineTask = () => {}',
    'react-native': "export const AppState = { currentState: 'active' }; export const Platform = { OS: 'ios' }",
    '../../storage/preferences': 'export const readPushNotificationsPreference = async () => ({ loaded: true, value: null })'
  })
  const { getDevicePushToken, addPushTokenListener } = await open('src/notifications/push-registration/push-token.ts')
  assert.equal(await getDevicePushToken(), null)
  addPushTokenListener(() => assert.fail('a computer gets the address'))
  const { shouldPresentNotificationOptIn } = await open('src/notifications/delivery-policy/notification-opt-in-gate.ts')
  assert.equal(await shouldPresentNotificationOptIn(), false)
  const { registerPushDismissalTask } = await open('src/notifications/dismissal/push-background-dismissal.ts')
  await registerPushDismissalTask()
  assert.deepEqual(asked, [])
})
test('the app looks for no update of the makers', skip, async () => {
  const open = release('prod', {
    'react-native': "export const AppState = { addEventListener() {} }; export const Platform = { OS: 'ios' }",
    react: 'export const useSyncExternalStore = () => {}',
    'expo-linking': '',
    '../../modules/orca-play-store-presence/src': 'export const OrcaPlayStorePresence = null',
    '../storage/app-update-preferences': 'export const loadAppUpdatePreferences = 0, saveAppUpdateCheck = 0, saveDismissedAppUpdateVersion = 0, EMPTY_APP_UPDATE_PREFERENCES = {}'
  })
  const { canCheckForAppUpdates } = await open('src/app-update/app-update-runtime.ts')
  assert.equal(canCheckForAppUpdates, false)
})
test('no report leaves the phone', skip, async () => {
  const { postMobileFeedback } = await release('prod')('src/diagnostics/mobile-feedback-post.ts')
  const post = { feedback: 'made-up', submissionType: 'crash', appVersion: '1', platform: 'ios' }
  // The release catches what the call throws, so the calls are counted.
  const sent = []
  assert.equal((await postMobileFeedback(post, async (to) => (sent.push(to), { ok: true }))).ok, false)
  assert.deepEqual(sent, [])
})
test('screens ask the switches before they offer notices or a report', skip, () => {
  for (const [file, line] of [
    ['settings/settings-menu-screen.tsx', "items={looks.filter(({ id }) => noticesOn || id !== 'notifications')}"],
    ['diagnostics/troubleshoot-view.tsx', "filter(({ id }) => noticesOn || id !== 'notifications')"],
    ['diagnostics/connection-diagnostics-view.tsx', 'const canSend = reportsOn && '],
    ['diagnostics/crash/MobileCrashReportPrompt.tsx', 'if (!reportsOn || ']
  ]) assert.ok(readFileSync(path.join(tree, 'mobile/src', file), 'utf8').includes(line), file)
})
