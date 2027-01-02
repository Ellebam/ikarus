// Looks into a finished phone app before anybody gets it: node fork/phone/look.mjs <Ikarus.app> <dev|staging|prod>
// Every find is one line and ends with exit code 1, so the build stops there.
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { readPlists } from './plist.mjs'
import { readTexts } from './texts.mjs'

const { builds } = JSON.parse(readFileSync(new URL('../own/mobile/ikarus/builds.json', import.meta.url), 'utf8'))
const [app, kind] = process.argv.slice(2)
if (!app || !Object.hasOwn(builds, kind ?? '') || !existsSync(path.join(app, 'Info.plist'))) {
  console.error('usage: node fork/phone/look.mjs <Ikarus.app> <dev|staging|prod>')
  process.exit(2)
}
const wanted = builds[kind]
const MAKERS = /orca|stably|lovecast/i
const finds = []
const find = (text) => finds.push(text)

const languages = readdirSync(app).filter((name) => name.endsWith('.lproj')).map((folder) => `${folder}/InfoPlist.strings`).filter((file) => existsSync(path.join(app, file)))
const [info, ...translated] = readPlists(['Info.plist', ...languages].map((file) => path.join(app, file)))
const same = (what, value, right) => {
  if (value !== right) find(`${what} is ${JSON.stringify(value)} and not ${JSON.stringify(right)}`)
}
same('the id', info.CFBundleIdentifier, wanted.id)
same('the name under the icon', info.CFBundleDisplayName, wanted.name)
same('the icon', info.CFBundleIcons?.CFBundlePrimaryIcon?.CFBundleIconName, kind)
// Expo adds the id as a second word for links.
const links = (info.CFBundleURLTypes ?? []).flatMap((entry) => entry.CFBundleURLSchemes).filter((link) => link !== wanted.id)
same('the words for links', links.sort().join(' '), wanted.link)
if (['releaseCommit', 'tree', 'commit', 'changes'].some((key) => !/^[0-9a-f]{40}$/.test(info.IkarusSource?.[key] ?? '')) || !info.IkarusSource.release) find('it does not say what it was made of')
if ('ITSAppUsesNonExemptEncryption' in info) find('it answers the question about encryption, which is answered by hand')
if (JSON.stringify(info.NSBonjourServices ?? '').includes('_expo')) find('it looks for a computer of a developer in the network')

// The app reads its own id from this file and decides with it which servers it may call.
const own = path.join(app, 'EXConstants.bundle/app.config')
if (existsSync(own)) {
  const settings = JSON.parse(readFileSync(own, 'utf8'))
  same('the id in its settings', settings.ios?.bundleIdentifier, wanted.id)
  same('the word for links in its settings', settings.scheme, wanted.link)
  for (const [key, value] of Object.entries(settings)) {
    if (MAKERS.test(JSON.stringify(value))) find(`its settings: ${key} names the makers`)
  }
} else find('its settings are missing')

// The code is packed, but its texts stand in it as they are. Two may lie on top of each other, so what follows an address says nothing.
const program = path.join(app, 'main.jsbundle')
const code = existsSync(program) ? readFileSync(program, 'latin1') : ''
if (!code) find('its code is missing')
// The thanks, and an entry of the sign-in that stays switched off.
const MAY = ['https://github.com/stablyai', 'https://login.onorca.dev']
const ADDRESS = /(?:https?|itms-apps):\/\/(?:[\w-]+\.)*(?:orca\.dev|onorca\.dev|stably\.ai)|https:\/\/(?:api\.)?github\.com\/(?:repos\/)?stablyai|id6766130217|lookup\?bundleId=com\.stably|x\.com\/orca_|details\?id=dev\.orca/gi
const addresses = [...code.matchAll(ADDRESS)].map(([address]) => address)
for (const address of new Set(addresses)) if (!MAY.includes(address)) find(`its code holds the address ${address}`)
if (addresses.filter((address) => address === MAY[0]).length > 1) find(`its code holds more than the thanks with ${MAY[0]}`)
if (code && !(code.includes('Lovecast Inc.') && code.includes('Permission is hereby granted'))) find('the page with the licences is empty')

// The name of the makers, in every text that the app holds. What stays is in fork/words.json with its reason, and no second list stands here.
const words = JSON.parse(readFileSync(new URL('../words.json', import.meta.url), 'utf8'))
// The title of the thanks, and the start of a line that programs look for (in the list under `alone`).
const WHOLE = ['Orca', 'Orca: ']
// Of our own texts only these name them: the thanks, the sentence on privacy and the page with the licences.
const OURS = ['Ikarus is built on Orca, which Lovecast Inc. gives to everybody', 'nothing to the makers of Orca.']
const STAYS = [...words.stay, ...words.compared].map(({ text }) => text).sort((a, b) => b.length - a.length)
const NAME = /(?<![A-Za-z0-9_])(?:Orca|ORCA|Stably|STABLY|Lovecast|LOVECAST)(?![A-Za-z0-9_])|(?<![\w.-])[\w.+-]*@(?:orca\.dev|onorca\.dev|stably\.ai)|(?<![\w.-])(?:[\w-]+\.)*(?:orca\.dev|onorca\.dev|stably\.ai)(?![\w-])/g
// Addresses that the code knows and never calls: the sign-in that stays switched off and the links that others share.
const KNOWN = ['https://login.onorca.dev', 'share.onorca.dev', 'share.orca.dev', 'app.orca.dev']
function named(text) {
  if (text.includes('Permission is hereby granted') || WHOLE.includes(text)) return null
  const rest = [...OURS, ...STAYS, ...KNOWN].reduce((left, part) => left.replaceAll(part, (found) => ' '.repeat(found.length)), text)
  const at = rest.search(NAME)
  return at < 0 ? null : JSON.stringify(text.slice(Math.max(0, at - 40), at + 40))
}
const said = code ? readTexts(readFileSync(program)) : null
if (code && !said) find('its code is packed in a way that this search cannot read')
if (said && said.languages !== 10) find(`its code holds ${said.languages} packed languages and not 10`)
for (const place of new Set((said?.texts ?? []).map(named))) if (place) find(`its code names the makers: ${place}`)

// Every other file: a sentence counts, a single word is the name of a part that nobody sees.
for (const entry of readdirSync(app, { recursive: true, withFileTypes: true })) {
  const file = path.relative(app, path.join(entry.parentPath, entry.name))
  if (!entry.isFile() || file === 'main.jsbundle' || file === 'Info.plist' || languages.includes(file)) continue
  const sentences = readFileSync(path.join(app, file), 'latin1').match(/[\t\n\x20-\x7e]{4,}/g) ?? []
  for (const place of new Set(sentences.filter((text) => text.trim().includes(' ')).map(named))) if (place) find(`${file} names the makers: ${place}`)
}

const questions = Object.entries(info).filter(([key]) => key.endsWith('UsageDescription'))
if (questions.length === 0) find('it asks for no right at all, so this is not the whole app')
const texts = [['Info.plist', info], ...translated.map((content, index) => [languages[index], content])]
if (texts.length < 12) find(`the questions stand in ${texts.length - 1} languages and not in 11`)
for (const [where, content] of texts) {
  for (const [key, value] of Object.entries(content)) {
    if (MAKERS.test(JSON.stringify(value))) find(`${where}: ${key} names the makers`)
  }
}

if (finds.length > 0) {
  console.log(finds.map((text) => `FOUND ${text}`).join('\n'))
  process.exit(1)
}
console.log(`${kind}: ${wanted.name}, ${wanted.id}, ${questions.length} questions in ${texts.length - 1} languages, nothing found`)
