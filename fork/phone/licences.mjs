// Writes the page with the licences of everything in the phone app: node fork/phone/licences.mjs <release with our changes>
// Needs the packages and the libraries, so build.sh runs it after both. A part without a licence stops the build.
import { existsSync, readdirSync, readFileSync, realpathSync, statSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { readPlists } from './plist.mjs'

const tree = path.resolve(process.argv[2])
const mobile = path.join(tree, 'mobile')
const json = (file) => JSON.parse(readFileSync(file, 'utf8'))
const texts = new Map()
const missing = []
function add(name, text) {
  const key = text.replace(/\r\n/g, '\n').trim()
  texts.set(key, [...new Set([...(texts.get(key) ?? []), name])])
}

add('Orca', readFileSync(path.join(tree, 'LICENSE'), 'utf8'))

const fonts = path.join(mobile, 'assets/fonts')
const used = [...new Set(readdirSync(fonts).filter((name) => name.endsWith('.woff2')).map((name) => name.split('-')[0]))]
for (const font of used) {
  const file = path.join(fonts, `${font}-OFL.txt`)
  if (existsSync(file)) add(`${font} (font)`, readFileSync(file, 'utf8'))
  else missing.push(`font ${font}`)
}

// Looks for a package as Node does, from the folder of the one that wants it upwards.
function find(name, from) {
  for (let folder = from; ; folder = path.dirname(folder)) {
    const place = path.join(folder, 'node_modules', name)
    if (existsSync(path.join(place, 'package.json'))) return realpathSync(place)
    if (folder === path.dirname(folder)) return null
  }
}
const seen = new Set()
function walk(folder, { dependencies = {}, optionalDependencies = {} }) {
  for (const name of Object.keys({ ...dependencies, ...optionalDependencies })) {
    const place = find(name, folder)
    if (!place) {
      if (!(name in optionalDependencies)) missing.push(`package ${name}`)
      continue
    }
    if (seen.has(place)) continue
    seen.add(place)
    const facts = json(path.join(place, 'package.json'))
    const files = readdirSync(place).filter((file) => /^(licen[cs]e|copying|notice)/i.test(file) && statSync(path.join(place, file)).isFile())
    for (const file of files) add(name, readFileSync(path.join(place, file), 'utf8'))
    // Some packages name their licence and bring no text.
    if (files.length === 0) {
      if (typeof facts.license === 'string') add(name, `Licence: ${facts.license}`)
      else missing.push(`licence of ${name}`)
    }
    walk(place, facts)
  }
}
walk(mobile, json(path.join(mobile, 'package.json')))

const pods = path.join(mobile, 'ios/Pods/Target Support Files')
const named = new Set()
const lists = (existsSync(pods) ? readdirSync(pods) : []).map((name) => path.join(pods, name, `${name}-acknowledgements.plist`)).filter((file) => existsSync(file))
if (lists.length === 0) missing.push('the list of the libraries')
for (const { PreferenceSpecifiers: parts } of readPlists(lists)) {
  for (const { Title: name, FooterText: text, License: licence } of parts) {
    if (!licence) continue
    add(name, text)
    named.add(name)
  }
}
// CocoaPods leaves out a library without a licence. One that lies in a package is covered by that package.
const lock = path.join(mobile, 'ios/Podfile.lock')
const [installed = '', rest = ''] = (existsSync(lock) ? readFileSync(lock, 'utf8') : '').split('\nDEPENDENCIES:')
const inPackages = new Set([...rest.matchAll(/^  "?([^\s":]+)"?:\n    :path:/gm)].map(([, name]) => name))
const libraries = new Set([...installed.matchAll(/^  - "?([^\s"/:(]+)/gm)].map(([, name]) => name))
if (libraries.size === 0) missing.push('the names of the libraries')
for (const name of libraries) if (!named.has(name) && !inPackages.has(name)) missing.push(`licence of ${name}`)

if (missing.length > 0) {
  console.error(missing.map((name) => `MISSING ${name}`).join('\n'))
  process.exit(1)
}
const licences = [...texts].map(([text, names]) => ({ names: names.sort(), text }))
writeFileSync(path.join(mobile, 'ikarus/licences.json'), `${JSON.stringify({ licences })}\n`)
console.log(`${seen.size} packages, ${used.length} fonts, ${licences.length} texts`)
