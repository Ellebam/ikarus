// Plants one fault after the other into a changed release and wants the named test to see it: node fork/phone/test/faults.mjs <changed release>
// A fault that no test sees ends with exit code 1. The files are put back after each one.
import { spawn } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'

const tree = path.resolve(process.argv[2])
const SETTINGS = 'mobile/ikarus/three-builds.cjs'
const BUILDS = 'mobile/ikarus/builds.json'
const SERVERS = 'mobile/ikarus/own-servers.ts'
const CLOSED = 'mobile/ikarus/closed.ts'
const FIRST = 'mobile/ikarus/first-pairing.ts'
const BOARD = 'mobile/ikarus/board.ts'
const FORM = 'mobile/ikarus/board-form.ts'
const ROW = 'mobile/ikarus/board-row.ts'
const NOTICE = 'mobile/ikarus/question-notice.ts'
const CLIENT = 'src/shared/ikarus/board-client.ts'
const VERBS = 'mobile/src/mobile-web-shell/bridge/native-capabilities/bridge-native-verbs.ts'
const FAULTS = [
  ['staging with the id of prod', BUILDS, '"ae.ikarus.mobile.staging"', '"ae.ikarus.mobile"', 'builds', 'staging has its own'],
  ['dev with the notices of finished apps', BUILDS, '"development"', '"production"', 'builds', 'dev has its own'],
  ['two builds with one link word', BUILDS, '"ikarus-dev"', '"ikarus"', 'builds', 'the three stand beside each other'],
  ['questions with the name of the makers', SETTINGS, "replace(/\\bOrca\\b/g, 'Ikarus')", "replace(/\\bOrca\\b/g, 'Orca')", 'builds', 'every question for a right'],
  ['a build without a name', SETTINGS, "Object.hasOwn(builds, kind ?? '')", 'true', 'builds', 'a build says which one it is'],
  ['the answer of the makers about encryption', SETTINGS, '{ ITSAppUsesNonExemptEncryption: ___, ...infoPlist }', 'infoPlist', 'builds', 'a build says which one it is'],
  ['the cache of the makers', SETTINGS, 'buildCacheProvider: ____, ', '', 'builds', 'no build reads or fills the cache'],
  ['a picture changed in one icon only', 'mobile/ikarus/icons/dev.icon/Assets/logo.svg', 'id="left-wings" fill="#ffcf46"', 'id="left-wings" fill="#000000"', 'builds', 'all three icons show'],
  ['a word for links that all builds share', SETTINGS, 'addGeneratedScheme: false', 'addGeneratedScheme: true', 'builds', 'no build shares a word for links'],
  ['the door for developers comes back', SETTINGS, "'./ikarus/no-developer.cjs', ", '', 'builds', 'no build looks for a computer'],
  ['an app that does not say what it was made of', SETTINGS, 'IkarusSource: {', 'Source: {', 'builds', 'each build names the release'],
  ['a build for Android', SETTINGS, "platforms: ['ios']", "platforms: ['ios', 'android']", 'builds', 'only the iPhone is built'],
  ['every build reaches test servers', SERVERS, '=== builds.dev.id', "!== 'x'", 'servers', 'the prod build'],
  ['no build reaches test servers', SERVERS, '=== builds.dev.id', "=== 'x'", 'servers', 'the dev build'],
  ['names for tests are not known', SERVERS, ' || TEST_NAME.test(hostname)', '', 'servers', 'the staging build'],
  ['any address is not known', SERVERS, 'UNSET.test(plain) || ', '', 'servers', 'the prod build'],
  ['an address that nobody can read passes', SERVERS, 'return true', 'return false', 'servers', 'the staging build'],
  ['an address without a name passes', SERVERS, "hostname === '' || ", '', 'servers', 'the staging build'],
  ['a mapped address is not known', SERVERS, "hostname.replace(/^::ffff:/i, '')", 'hostname', 'servers', 'the staging build'],
  ['the relay is not looked at', SERVERS, '[offer.relay.directorUrl, offer.relay.cellUrl]', '[]', 'servers', 'the prod build'],
  ['a computer behind a relay cannot pair', SERVERS, '!offer.relay || !isLoopbackEndpoint(offer.endpoint)', 'true', 'servers', 'the prod build'],
  ['the last try of the release comes back', 'mobile/src/pairing/pairing-direct-candidate.ts', 'mayReachTestServers && ', '', 'servers', 'the staging build'],
  ['our own link word is not read', 'mobile/src/pairing/pairing.ts', "if (/^(?:orca|ikarus(?:-staging|-dev)?):", 'if (/^(?:orca):', 'servers', 'the prod build'],
  ['the guard lets the makers through', 'mobile/ikarus/closed-doors.ts', 'MAKERS.test(host) || ', '', 'doors', 'the prod build'],
  ['the guard forgets their part of GitHub', 'mobile/ikarus/closed-doors.ts', 'MAKERS_PART[host]?.test(part)', 'false', 'doors', 'the staging build'],
  ['a dot at the end of a name opens the guard', 'mobile/ikarus/closed-doors.ts', ".replace(/\\.$/, '')", '', 'doors', 'the prod build'],
  ['a letter as a number opens the guard', 'mobile/ikarus/closed-doors.ts', 'return decodeURIComponent(text)', 'return text', 'doors', 'the prod build'],
  ['two strokes open the guard', 'mobile/ikarus/closed-doors.ts', ".replace(/\\/+/g, '/')", '', 'doors', 'the prod build'],
  ['a redirect goes around the guard', 'mobile/ikarus/closed-doors.ts', 'call(input, { ...init, redirect })', 'call(input, init)', 'doors', 'the dev build'],
  ['the old way to call goes around the guard', 'mobile/ikarus/closed-doors.ts', 'if (doors.XMLHttpRequest)', 'if (false)', 'doors', 'the dev build'],
  ['the guard lets test servers through', 'mobile/ikarus/closed-doors.ts', '!mayReachTestServers && isTestServer(address)', 'false', 'doors', 'the prod build'],
  ['the guard stands behind other code', 'mobile/index.js', "import './ikarus/closed-doors'\n", '', 'doors', 'the dev build'],
  ['connections go around the guard', 'mobile/ikarus/closed-doors.ts', 'return reason ? new ClosedSocket(String(args[0]), reason) : ', 'return ', 'doors', 'the prod build'],
  ['notices come back', CLOSED, 'noticesOn: boolean = false', 'noticesOn: boolean = true', 'closed', 'the phone asks for no notices'],
  ['the look for updates comes back', CLOSED, 'updatesOn: boolean = false', 'updatesOn: boolean = true', 'closed', 'looks for no update'],
  ['help for notices comes back', 'mobile/src/diagnostics/troubleshoot-view.tsx', ".filter(({ id }) => noticesOn || id !== 'notifications')", '', 'closed', 'screens ask the switches'],
  ['reports go to the makers again', 'mobile/src/diagnostics/mobile-feedback-post.ts', 'string | null = null', "string | null = 'https://orca.dev/v1/feedback'", 'closed', 'no report leaves'],
  ['the button for a report comes back', 'mobile/src/diagnostics/connection-diagnostics-view.tsx', 'reportsOn && ', '', 'closed', 'screens ask the switches'],
  ['a page signed by the makers counts', 'mobile/src/mobile-web-shell/app-page/page-signature.ts', "const testKey = ''", "const testKey = process.env.EXPO_PUBLIC_ORCA_PAGE_TEST_KEY ?? ''", 'closed', 'no page is trusted'],
  ['a link to the makers comes back', 'mobile/src/home/GetOrcaLine.tsx', "'https://github.com/Ellebam/ikarus'", "'https://orca.dev/download'", 'links', 'no file of the app'],
  ['the old about page comes back', 'mobile/src/settings/screens/about.tsx', "'../../../ikarus/about-screen'", "'../about-screen'", 'links', 'no file of the app'],
  ['privacy opens something else', 'mobile/src/settings/mobile-settings-menu-items.ts', "push('/ikarus/privacy')", "push('/about')", 'links', 'privacy opens'],
  ['a page of ours has two title bars', 'mobile/app/ikarus/privacy.tsx', '<Stack.Screen options={{ headerShown: false }} />', '', 'links', 'one title bar'],
  ['a computer is told a release', 'mobile/src/host-screen/identity/updates/host-orca-update-check.ts', 'updatesOn ? await newestOrcaReleaseTag() : null', 'await newestOrcaReleaseTag()', 'links', 'never told'],
  ['the first pairing says nothing', FIRST, 'computers.length > 0', 'true', 'pairing', 'the first pairing says'],
  ['a no pairs all the same', FIRST, 'resolve(false)', 'resolve(true)', 'pairing', 'the first pairing says'],
  ['the question comes after the connection', 'mobile/src/pairing/use-first-pairing.ts', 'const agreed = await agreesToPair()', 'const agreed = true', 'pairing', 'scan, paste and link'],
  ['the log shows a link', 'mobile/ikarus/log.ts', ".replace(PAIRING_LINK, '$1://pair[redacted]')", '', 'log', 'the log hides'],
  ['the log shows a field', 'mobile/ikarus/log.ts', '|ticket', '', 'log', 'the log hides'],
  ['a board without encryption', BOARD, "url.protocol === 'https:'", 'true', 'board', 'the board is a whole'],
  ['a board with more than its name', BOARD, '(url.href === bare || url.href === `${bare}/`)', 'true', 'board', 'the board is a whole'],
  ['a stored board is believed', BOARD, 'kept === null ? null : boardAddress(kept)', 'kept', 'board', 'the board is a whole'],
  ['the app does not say who it is', CLIENT, 'Origin: APP_SENDER, ', '', 'board', 'the phone reads and answers'],
  ['the board may send the app on', CLIENT, "redirect: 'error',", '', 'board', 'the phone reads and answers'],
  ['a clock that the phone lacks', CLIENT, 'signal: after(patience)', 'signal: AbortSignal.timeout(patience)', 'board', 'the phone reads and answers'],
  ['a silent board holds the app', CLIENT, '() => end.abort()', '() => {}', 'board', 'the phone reads and answers'],
  ['a second tap does not take back', FORM, 'draft.choice === key ? undefined : key', 'key', 'board', 'a tap picks'],
  ['a wrong range gets a wrong reason', FORM, 'The first number is larger than the second.', 'Type both numbers.', 'board', 'the app says what is wrong'],
  ['the only field is a note', FORM, ": 'Your answer'", ": 'Note'", 'board', 'the app says what is wrong'],
  ['the keyboard hides what is wrong', 'mobile/ikarus/board-question.tsx', '    Keyboard.dismiss()\n', '', 'board', 'the screen is drawn'],
  ['no way back to the board of before', 'mobile/app/ikarus/board.tsx', 'label="Cancel" onPress={() => setChanging(false)}', 'label="Cancel" onPress={save}', 'board', 'the screen is drawn'],
  ['a typo in a number is dropped', FORM, ': Number.NaN', ': undefined', 'board', 'a tap picks'],
  ['an approval without its target', FORM, ', ...parts]', ']', 'board', 'a press shows'],
  ['an approval without its text', FORM, '...(text ? [text] : []), ', '', 'board', 'a press shows'],
  ['a long command is cut', 'mobile/ikarus/board-question.tsx', 'subtitle={more}\n                  subtitleMono\n                  subtitleLines={0}', 'subtitle={more}\n                  subtitleMono', 'board', 'a press shows'],
  ['a drawing is answered unseen', FORM, 'if (context.startsWith(DRAWING))', 'if (false)', 'board', 'a press shows'],
  ['pictures are answered unseen', FORM, 'Array.isArray(images) && images.length > 0', 'false', 'board', 'a press shows'],
  ['no way leads to the page of the board', 'mobile/ikarus/board-question.tsx', 'openExternalLink(page)', 'undefined', 'board', 'a press shows'],
  ['an unclear answer counts as saved', FORM, "'Your answer was sent, but no clear reply came back.", "'The board has saved your answer.", 'board', 'a press shows'],
  ['a page may ask for the board', VERBS, "  'native.clipboard.write',\n", "  'native.clipboard.write',\n  'native.board.answer' as 'native.clipboard.write',\n", 'board', 'a page that asks'],
  ['a page may change the board address', 'mobile/src/mobile-web-shell/page-storage/page-storage-keys.ts', "  'orca:hostDockWidth',\n", "  'orca:hostDockWidth',\n  'ikarus:board',\n", 'board', 'a page that asks'],
  ['the board screen reads its address', 'mobile/app/ikarus/board.tsx', "import { Stack, useRouter }", "import { Stack, useLocalSearchParams, useRouter }", 'board', 'the screen is drawn'],
  ['no way leads to the board', 'mobile/src/settings/mobile-settings-menu-items.ts', '...boardRow(push)', '', 'board', 'the screen is drawn'],
  ['an agent asks Google for its sign', 'mobile/src/components/icons/MobileAgentIcon.tsx', "<AgentLetterIcon letter={(explicitLabel ?? agent.label).charAt(0).toUpperCase()} size={size} />", '<FaviconIcon domain={agent.faviconDomain} size={size} />', 'links', 'no agent asks Google'],
  ['the account page of the makers', 'mobile/app/account.tsx', "import { NoAccount as AccountScreen } from '../ikarus/no-account'", "import { AccountScreen } from '../src/account/screens/AccountScreen'", 'links', 'the account page'],
  ['an old computer is sent to the makers', 'src/shared/remote-runtime/protocol/protocol-compat.ts', 'Update Ikarus on that computer', 'Open orca.dev/download', 'links', 'a computer that is too old'],
  ['the help offers the relay', 'mobile/src/diagnostics/troubleshoot-common-issues.tsx', "'home.screen.sameNetworkOnly'", "'diagnostics.troubleshootCommonIssues.relayAnywhere'", 'links', 'no language offers the relay'],
  ['one language offers an account', 'mobile/src/i18n/locales/pt.json', 'ou pelo Tailscale."', 'ou pelo Tailscale. Entre na sua conta."', 'links', 'no language offers the relay'],
  ['the field shows a link of the makers', 'mobile/src/pairing/PastePairingCodeSheet.tsx', "'Paste pairing code')}\n      submitLabel", "'orca://pair')}\n      submitLabel", 'pairing', 'the field for a code'],
  ['the keyboard covers a note that grows', 'mobile/app/ikarus/board.tsx', 'onContentSizeChange={follow}', '', 'board', 'the note and its button'],
  ['an answer goes to a board that is off', FORM, "'unreachable' ? 'not-sent'", "'none' ? 'not-sent'", 'board', 'a board that is off'],
  ['an answer meets a newer question', FORM, '(await openBoard(page).questions()).state', "'ready'", 'board', 'a board that is off'],
  ['a half answer goes without a question', 'mobile/app/ikarus/board.tsx', "half ? setAsking('leave') : ", '', 'board', 'a half answer'],
  ['a swipe throws a half answer away', 'mobile/app/ikarus/board.tsx', "useHoldScreen(half, () => setAsking('leave'))", '', 'board', 'a half answer'],
  ['a note alone counts as nothing', FORM, "note ?? '', ...typed", "...typed", 'board', 'a half answer'],
  ['a question with pictures does not say what it is about', 'mobile/ikarus/board-question.tsx', 'explained(question) ?', 'elsewhere === null && explained(question) ?', 'board', 'a question with pictures'],
  ['a drawing shows its plan', FORM, "context !== '' && !context.startsWith(DRAWING)", "context !== ''", 'board', 'a question with pictures'],
  ['an old warning stays', FORM, '=== OUTCOME_SAYS.unclear ? problem : null', '!== null ? problem : null', 'board', 'a warning about the draft'],
  ['the address stays', BOARD, 'await AsyncStorage.removeItem(KEY)', '', 'board', 'the address of the board can'],
  ['a tap opens a question that is not open', ROW, "state !== 'ready' || questions.some((question) => question.number === number)", 'true', 'board', 'a tap on a notice'],
  ['a tap without the board says nothing', ROW, "state !== 'ready' || questions.some", 'questions.some', 'board', 'a tap on a notice'],
  ['an old tap opens a question later', ROW, '    asked = null\n    push', '    push', 'board', 'a tap on a notice'],
  ['a tap opens its question twice', ROW, '  asked = null\n  return', '  return', 'board', 'a tap on a notice'],
  ['a tap that waits is forgotten', ROW, "  if (state !== 'ready') {\n    return null\n  }\n", '', 'board', 'a tap on a notice'],
  ['any end of the id counts', NOTICE, '[\\w-]{43}$/', '[\\w-]{43}/', 'board', 'a tap on a notice'],
  ['a number with a zero before it counts', NOTICE, '[1-9]\\d{0,8}', '\\d{1,9}', 'board', 'a tap on a notice'],
  ['a broken notice opens a page of a computer', NOTICE, "return id.startsWith('ikarus-question:')", 'return number !== undefined', 'board', 'a tap on a notice'],
  ['the id is read from the name that the system gives', NOTICE, "readOrcaPushPayload(readNativeNotificationData(request))?.notificationId ?? ''", '(request as unknown as { identifier: string }).identifier', 'board', 'a tap on a notice'],
  ['a tap goes past our question', 'mobile/app/_layout.tsx', 'isQuestionNotice(response.notification.request) ? null : ', '', 'board', 'a tap on a notice'],
  ['the screen forgets the tapped question', 'mobile/app/ikarus/board.tsx', 'setPicked(askedQuestion(read))', '', 'board', 'a tap on a notice'],
  ['another project at Expo', BUILDS, 'af955e97', 'bf955e97', 'cloud', 'every build belongs'],
  ['the owner is not said', SETTINGS, 'owner: expo.owner,', '', 'cloud', 'every build belongs']
]
const run = (test, wanted) =>
  new Promise((resolve) => {
    let output = ''
    const program = spawn(process.execPath, ['--test', '--test-reporter=tap', '--test-timeout=30000', `--test-name-pattern=${wanted}`, new URL(`${test}.test.mjs`, import.meta.url).pathname], {
      env: { ...process.env, IKARUS_TREE: tree }
    })
    program.stdout.on('data', (part) => (output += part))
    program.on('close', () => resolve(output))
  })
let missed = 0
async function plant([name, file, from, to, test, wanted]) {
  const place = path.join(tree, file)
  const good = readFileSync(place, 'utf8')
  if (good.split(from).length !== 2) throw new Error(`${name}: the place for the fault is not there once`)
  try {
    writeFileSync(place, good.replace(from, () => to))
    const red = (await run(test, wanted)).split('\n').some((line) => /^not ok/.test(line) && line.includes(wanted))
    if (!red) missed += 1
    console.log(`${red ? 'seen  ' : 'MISSED'} ${name}`)
  } finally {
    writeFileSync(place, good)
  }
}
// Tests that run beside each other read different files, so their faults do not meet. Links reads every file, so it runs alone.
const alone = async (test) => {
  for (const fault of FAULTS.filter((entry) => entry[4] === test)) await plant(fault)
}
await Promise.all(['builds', 'servers', 'closed', 'pairing', 'log'].map(alone))
await Promise.all(['doors', 'board', 'cloud'].map(alone))
await alone('links')
console.log(`${FAULTS.length - missed} of ${FAULTS.length} faults seen`)
process.exit(missed === 0 ? 0 : 1)
