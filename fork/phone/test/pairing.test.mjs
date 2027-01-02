// The first pairing says where chats stay and who gets them, and waits for a yes.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import path from 'node:path'
import test from 'node:test'
import { release, tree } from './release.mjs'

const skip = { skip: tree ? false : 'needs IKARUS_TREE' }

test('the first pairing says where chats stay, a no pairs nothing, a yes counts once', skip, async () => {
  globalThis.said = []
  globalThis.computers = []
  const open = release('prod', {
    'react-native': 'export const Alert = { alert: (...all) => said.push(all) }',
    '../src/host-catalog/host-store': 'export const loadHosts = async () => { if (computers === null) throw new Error("no store"); return computers }'
  })
  const { agreesToPair } = await open('ikarus/first-pairing.ts')
  const answer = async (word) => {
    const before = said.length
    const agreed = agreesToPair()
    await new Promise((resolve) => setTimeout(resolve, 5))
    if (said.length === before) return [await agreed, 'not asked']
    said.at(-1)[2].find(({ text }) => text === word).onPress()
    return [await agreed, 'asked']
  }
  globalThis.computers = [{}]
  assert.deepEqual(await answer('Pair'), [true, 'not asked'], 'with a computer there it was said before')
  globalThis.computers = null
  assert.deepEqual(await answer('Cancel'), [false, 'asked'], 'a list that cannot be read counts as empty')
  globalThis.computers = []
  assert.deepEqual(await answer('Cancel'), [false, 'asked'])
  assert.deepEqual(await answer('Pair'), [true, 'asked'])
  assert.deepEqual(await answer('Pair'), [true, 'not asked'])
  const [title, text] = said[0]
  assert.match(title, /stay on your computers/)
  assert.match(text, /agents there send what you write, and the files they read for it, to the companies that make them/)
})
test('scan, paste and link all pass the question before anything connects', skip, () => {
  const code = (file) => readFileSync(path.join(tree, 'mobile', file), 'utf8')
  const pair = code('src/pairing/use-first-pairing.ts')
  const start = pair.indexOf('async function pair(')
  assert.ok(start > 0 && pair.indexOf('await agreesToPair()', start) < pair.indexOf('startPreProfilePairing({', start) && pair.includes('await agreesToPair()'))
  for (const screen of ['app/pair-scan.tsx', 'app/pair-confirm.tsx']) assert.match(code(screen), /const pairing = useFirstPairing\(/)
})
test('the camera names a wrong code and knows no download code of the makers', skip, async () => {
  const { getPairingScanErrorMessage } = await release('prod')('ikarus/scan-error.ts')
  for (const code of ['https://orca.dev/download/android', 'hello']) assert.equal(getPairingScanErrorMessage(code, (_, text) => text), 'Not a valid Ikarus QR code')
  assert.ok(readFileSync(path.join(tree, 'mobile/app/pair-scan.tsx'), 'utf8').includes("from '../ikarus/scan-error'"))
})
test('the field for a code shows no link of the makers', skip, () => {
  const sheet = readFileSync(path.join(tree, 'mobile/src/pairing/PastePairingCodeSheet.tsx'), 'utf8')
  assert.match(sheet, /placeholder=\{t\('app\.pairScan\.pasteCodeTitle', 'Paste pairing code'\)\}/)
  assert.doesNotMatch(sheet, /orca:/)
})
