// Looks into a finished phone app before anybody gets it: node fork/phone/look.mjs <Ikarus.app> <dev|staging|prod>
// Every find is one line and ends with exit code 1, so the build stops there.
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { readPlists } from './plist.mjs'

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
const settings = JSON.parse(readFileSync(path.join(app, 'EXConstants.bundle/app.config'), 'utf8'))
same('the id in its settings', settings.ios?.bundleIdentifier, wanted.id)
same('the word for links in its settings', settings.scheme, wanted.link)
for (const [key, value] of Object.entries(settings)) {
  if (MAKERS.test(JSON.stringify(value))) find(`its settings: ${key} names the makers`)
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
