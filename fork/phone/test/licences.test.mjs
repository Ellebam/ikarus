// The page with the licences names every part of the app, and a part without a licence stops the build.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import test from 'node:test'

const LICENCES = new URL('../licences.mjs', import.meta.url).pathname
const PODS = 'mobile/ios/Pods/Target Support Files/Pods-App/Pods-App-acknowledgements.plist'
const LOCK = 'mobile/ios/Podfile.lock'
const lock = (...names) => `PODS:\n${names.map((name) => `  - ${name}/Core (1.0)\n`).join('')}  - Local (1.0)\n\nDEPENDENCIES:\n  - Local\n\nEXTERNAL SOURCES:\n  Local:\n    :path: "../node_modules/one"\n`
const part = (name, licence, text) =>
  `<dict><key>Title</key><string>${name}</string>${licence ? `<key>License</key><string>${licence}</string>` : ''}<key>FooterText</key><string>${text}</string></dict>`
const libraries = (...parts) =>
  `<?xml version="1.0"?><plist version="1.0"><dict><key>PreferenceSpecifiers</key><array>${part('Acknowledgements', '', 'made by hand')}${parts.join('')}${part('', '', 'the end')}</array></dict></plist>`

function write(change = {}) {
  const tree = mkdtempSync(path.join(tmpdir(), 'ikarus-licences-'))
  const files = {
    LICENSE: 'MIT, the makers\n',
    'mobile/package.json': '{"dependencies":{"one":"1"},"devDependencies":{"tool":"1"}}',
    'mobile/assets/fonts/Made-Regular.woff2': '',
    'mobile/assets/fonts/Made-OFL.txt': 'OFL, the font',
    'mobile/node_modules/one/package.json': '{"dependencies":{"deep":"1"},"optionalDependencies":{"elsewhere":"1"}}',
    'mobile/node_modules/one/LICENSE.md': 'MIT, one',
    'mobile/node_modules/one/node_modules/deep/package.json': '{"license":"ISC"}',
    'mobile/node_modules/tool/package.json': '{}',
    'mobile/ikarus/builds.json': '{}',
    [PODS]: libraries(part('Library', 'MIT', 'MIT, the library'), part('Twin', 'MIT', 'MIT, one')),
    [LOCK]: lock('Library', 'Twin'),
    ...change
  }
  for (const [name, text] of Object.entries(files)) {
    if (text === null) continue
    mkdirSync(path.dirname(path.join(tree, name)), { recursive: true })
    writeFileSync(path.join(tree, name), text)
  }
  const { status, stderr } = spawnSync(process.execPath, [LICENCES, tree], { encoding: 'utf8' })
  const page = status === 0 ? JSON.parse(readFileSync(path.join(tree, 'mobile/ikarus/licences.json'), 'utf8')).licences : null
  rmSync(tree, { recursive: true })
  return { status, stderr, page }
}

test('every part of the app stands on the page, equal texts once', () => {
  const { page, stderr } = write()
  assert.deepEqual(page, [
    { names: ['Orca'], text: 'MIT, the makers' },
    { names: ['Made (font)'], text: 'OFL, the font' },
    { names: ['Twin', 'one'], text: 'MIT, one' },
    { names: ['deep'], text: 'Licence: ISC' },
    { names: ['Library'], text: 'MIT, the library' }
  ], stderr)
})
for (const [name, change, wanted] of [
  ['a package without a licence', { 'mobile/node_modules/one/node_modules/deep/package.json': '{}' }, /MISSING licence of deep/],
  ['a package that is not there', { 'mobile/node_modules/one/node_modules/deep/package.json': null }, /MISSING package deep/],
  ['a font without a licence', { 'mobile/assets/fonts/Made-OFL.txt': null }, /MISSING font Made/],
  ['a library without a licence', { [LOCK]: lock('Library', 'Bare') }, /MISSING licence of Bare/],
  ['no names of the libraries', { [LOCK]: null }, /MISSING the names of the libraries/],
  ['no list of the libraries', { [PODS]: null }, /MISSING the list of the libraries/]
]) {
  test(`${name} stops the build`, () => {
    const { status, stderr } = write(change)
    assert.equal(status, 1)
    assert.match(stderr, wanted)
  })
}
