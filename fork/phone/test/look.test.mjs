// The look into a finished phone app finds each planted fault, and nothing in a good one.
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import test from 'node:test'

const LOOK = new URL('../look.mjs', import.meta.url).pathname
const { builds } = JSON.parse(readFileSync(new URL('../../own/mobile/ikarus/builds.json', import.meta.url), 'utf8'))
const LANGUAGES = ['en', 'zh-Hans', 'zh-Hant', 'ja', 'ko', 'es', 'fr', 'pt-BR', 'ru', 'tr', 'de']

function look(kind, change = () => {}, languages = LANGUAGES) {
  const app = mkdtempSync(path.join(tmpdir(), 'ikarus-look-'))
  const { name, id, link } = builds[kind]
  const info = {
    CFBundleIdentifier: id,
    CFBundleDisplayName: name,
    CFBundleIcons: { CFBundlePrimaryIcon: { CFBundleIconName: kind } },
    CFBundleURLTypes: [{ CFBundleURLSchemes: [link, id] }],
    NSCameraUsageDescription: 'Allow Ikarus to use the camera.'
  }
  const texts = Object.fromEntries(languages.map((language) => [language, { NSCameraUsageDescription: 'Ikarus' }]))
  const config = { name, scheme: link, ios: { bundleIdentifier: id } }
  change(info, texts, config)
  mkdirSync(path.join(app, 'EXConstants.bundle'))
  writeFileSync(path.join(app, 'EXConstants.bundle/app.config'), JSON.stringify(config))
  const write = (file, content) => {
    mkdirSync(path.dirname(path.join(app, file)), { recursive: true })
    writeFileSync(path.join(app, file), JSON.stringify(content))
    execFileSync('plutil', ['-convert', 'binary1', path.join(app, file)])
  }
  write('Info.plist', info)
  for (const [language, text] of Object.entries(texts)) write(`${language}.lproj/InfoPlist.strings`, text)
  const result = spawnSync(process.execPath, [LOOK, app, kind], { encoding: 'utf8' })
  rmSync(app, { recursive: true })
  return { code: result.status, found: result.stdout.split('\n').filter((line) => line.startsWith('FOUND')) }
}
const onlyOnMac = { skip: process.platform === 'darwin' ? false : 'needs plutil' }

test('a good app of each build passes', onlyOnMac, () => {
  for (const kind of Object.keys(builds)) assert.deepEqual(look(kind), { code: 0, found: [] })
})

const FAULTS = {
  'the id of another build': [(info) => (info.CFBundleIdentifier = builds.prod.id), /the id is/],
  'the name of the makers': [(info) => (info.CFBundleDisplayName = 'Orca'), /the name under the icon is/],
  'the icon of another build': [(info) => (info.CFBundleIcons.CFBundlePrimaryIcon.CFBundleIconName = 'icon'), /the icon is/],
  'a second word for links': [(info) => info.CFBundleURLTypes[0].CFBundleURLSchemes.push('orca'), /the words for links are|the words for links is/],
  'a copied answer about encryption': [(info) => (info.ITSAppUsesNonExemptEncryption = false), /encryption/],
  'a question that names the makers': [(info) => (info.NSMicrophoneUsageDescription = 'Allow Orca to listen.'), /Info\.plist: NSMicrophoneUsageDescription/],
  'a door for developers': [(info) => (info.NSBonjourServices = ['_expo._tcp']), /looks for a computer of a developer/],
  'the same in one language': [(_, texts) => (texts.tr.NSCameraUsageDescription = 'Orca'), /tr\.lproj\/InfoPlist\.strings/],
  'the id of another build in the settings that the app reads': [(_info, _texts, config) => (config.ios.bundleIdentifier = builds.dev.id), /the id in its settings is/],
  'the link word of another build in them': [(_info, _texts, config) => (config.scheme = 'orca'), /the word for links in its settings is/],
  'the name of the makers in them': [(_info, _texts, config) => (config.extra = { site: 'https://orca.dev' }), /its settings: extra names the makers/],
  'a language that is gone': [(_, texts) => delete texts.ja, /stand in 10 languages/]
}
for (const [fault, [change, line]] of Object.entries(FAULTS)) {
  test(`found: ${fault}`, onlyOnMac, () => {
    const { code, found } = look('staging', change)
    assert.equal(code, 1)
    const wanted = found.filter((text) => line.test(text))
    assert.equal(wanted.length, 1, found.join('\n'))
  })
}
