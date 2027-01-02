// The look into a finished phone app finds each planted fault, and nothing in a good one.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import test from 'node:test'
import { gzipSync } from 'node:zlib'
import { writePlists } from '../plist.mjs'

const LOOK = new URL('../look.mjs', import.meta.url).pathname
const { builds } = JSON.parse(readFileSync(new URL('../../own/mobile/ikarus/builds.json', import.meta.url), 'utf8'))
const LANGUAGES = ['en', 'zh-Hans', 'zh-Hant', 'ja', 'ko', 'es', 'fr', 'pt-BR', 'ru', 'tr', 'de']

const pack = (value) => gzipSync(JSON.stringify(value)).toString('base64')
const GOOD_TEXTS = [
  'Permission is hereby granted, by Lovecast Inc.',
  'https://github.com/stablyai/orca',
  'Height',
  'https://login.onorca.dev',
  'icewaits',
  '/orca.deviceName',
  'Orca',
  'orcaBridge',
  'Mention [Orca: a mark that both sides read]',
  `Größe ${'x'.repeat(300)}`,
  '設定',
  pack('ok'),
  ...Array.from({ length: 10 }, (_, index) => pack({ home: { title: `Ikarus ${index}` } }))
]

/** The smallest file with the table of texts that the finished app has. */
function packed(texts) {
  const header = Buffer.alloc(128)
  const short = []
  const far = []
  const store = []
  let place = 0
  for (const text of texts) {
    const wide = /[^\0-\xff]/.test(text)
    const bytes = Buffer.from(text, wide ? 'utf16le' : 'latin1')
    if (text.length < 255) short.push((text.length << 24) | (place << 1) | (wide ? 1 : 0))
    else {
      short.push((255 << 24) | (far.length << 1) | (wide ? 1 : 0))
      far.push([place, text.length])
    }
    store.push(bytes)
    place += bytes.length
  }
  const numbers = (list) => Buffer.from(Uint32Array.from(list.map((number) => number >>> 0)).buffer)
  header.writeUInt32LE(0x03bc1fc6, 0)
  ;[2, 1, 3, texts.length, far.length, place].forEach((number, index) => header.writeUInt32LE(number, 40 + index * 4))
  return Buffer.concat([header, Buffer.alloc(2 * 12 + 4 + 3 * 4), numbers(short), numbers(far.flat()), ...store])
}

function look(kind, change = () => {}, languages = LANGUAGES) {
  const app = mkdtempSync(path.join(tmpdir(), 'ikarus-look-'))
  const { name, id, link } = builds[kind]
  const info = {
    CFBundleIdentifier: id,
    CFBundleDisplayName: name,
    CFBundleIcons: { CFBundlePrimaryIcon: { CFBundleIconName: kind } },
    CFBundleURLTypes: [{ CFBundleURLSchemes: [link, id] }],
    NSCameraUsageDescription: 'Allow Ikarus to use the camera.',
    IkarusSource: { release: 'v1.0.0', releaseCommit: 'a'.repeat(40), tree: 'b'.repeat(40), commit: 'c'.repeat(40), changes: 'd'.repeat(40), openFiles: 0 }
  }
  const texts = Object.fromEntries(languages.map((language) => [language, { NSCameraUsageDescription: 'Ikarus' }]))
  const config = { name, scheme: link, ios: { bundleIdentifier: id } }
  const files = { texts: [...GOOD_TEXTS], settings: true, more: {} }
  change(info, texts, config, files)
  if (files.settings) {
    mkdirSync(path.join(app, 'EXConstants.bundle'))
    writeFileSync(path.join(app, 'EXConstants.bundle/app.config'), JSON.stringify(config))
  }
  if (files.texts.length > 0) writeFileSync(path.join(app, 'main.jsbundle'), files.raw ?? packed(files.texts))
  for (const [file, content] of Object.entries(files.more)) writeFileSync(path.join(app, file), content)
  for (const language of Object.keys(texts)) mkdirSync(path.join(app, `${language}.lproj`))
  writePlists([['Info.plist', info], ...Object.entries(texts).map(([language, text]) => [`${language}.lproj/InfoPlist.strings`, text])].map(([file, content]) => [path.join(app, file), content]))
  const result = spawnSync(process.execPath, [LOOK, app, kind], { encoding: 'utf8' })
  rmSync(app, { recursive: true })
  return { code: result.status, found: result.stdout.split('\n').filter((line) => line.startsWith('FOUND')) }
}

test('a good app of each build passes', () => {
  for (const kind of Object.keys(builds)) assert.deepEqual(look(kind), { code: 0, found: [] })
})

const FAULTS = {
  'no word about what it was made of': [(info) => delete info.IkarusSource, /what it was made of/],
  'one value too few': [(info) => delete info.IkarusSource.changes, /what it was made of/],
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
  'no settings at all': [(_info, _texts, _config, files) => (files.settings = false), /its settings are missing/],
  'no code at all': [(_info, _texts, _config, files) => (files.texts = []), /its code is missing/],
  'an address of the makers in the code': [(_info, _texts, _config, files) => files.texts.push('https://www.orca.deviceName'), /holds the address https:\/\/www\.orca\.dev$/],
  'their releases in the code': [(_info, _texts, _config, files) => files.texts.push('https://api.github.com/repos/stablyai/orca'), /holds the address https:\/\/api\.github/],
  'a second link to them': [(_info, _texts, _config, files) => files.texts.push('https://github.com/stablyai/orca/issues'), /more than the thanks/],
  'a page without licences': [(_info, _texts, _config, files) => (files.texts = files.texts.slice(1)), /licences is empty/],
  'their name in a text': [(_info, _texts, _config, files) => files.texts.push('Welcome to Orca'), /code names the makers: "Welcome to Orca"/],
  'their name in a long text': [(_info, _texts, _config, files) => files.texts.push(`${'y'.repeat(400)} Orca`), /code names the makers/],
  'their name between other letters': [(_info, _texts, _config, files) => files.texts.push('設定 Orca 設定'), /code names the makers/],
  'their name beside a text that stays': [(_info, _texts, _config, files) => files.texts.push('[Orca: a mark] by Orca'), /code names the makers/],
  'their name in one packed language': [(_info, _texts, _config, files) => files.texts.splice(-1, 1, pack({ a: { b: 'Willkommen bei Orca' } })), /code names the makers: "Willkommen bei Orca"/],
  'their mail address': [(_info, _texts, _config, files) => files.texts.push('Email help@stably.ai'), /code names the makers: "Email help@stably\.ai"/],
  'a packed language that is gone': [(_info, _texts, _config, files) => files.texts.pop(), /holds 9 packed languages and not 10/],
  'code that nobody can read': [(_info, _texts, _config, files) => (files.raw = Buffer.from(`${GOOD_TEXTS[0]} x`)), /cannot read/],
  'their name in the program itself': [(_info, _texts, _config, files) => (files.more.IkarusStaging = '\0\x01Orca is not allowed to add to Photos\0Orca\0'), /IkarusStaging names the makers/],
  'a language that is gone': [(_, texts) => delete texts.ja, /stand in 10 languages/]
}
for (const [fault, [change, line]] of Object.entries(FAULTS)) {
  test(`found: ${fault}`, () => {
    const { code, found } = look('staging', change)
    assert.equal(code, 1)
    const wanted = found.filter((text) => line.test(text))
    assert.equal(wanted.length, 1, found.join('\n'))
  })
}
