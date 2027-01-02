// Makes the guides of Ikarus from the pages of Orca and our own: node fork/guides.mjs <folder>
// The pages of Orca are only read. Ours lie in fork/guides: pages/ stands in the place of a page or is new, blocks/ stands in front of one,
// and guides.json says what is left out, which sentences change and which pages of docs/ come in. Each entry there has its reason.
// A page that cannot be made right stops the build, and then nothing is written. Nothing is fetched or installed.
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, posix, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const fork = dirname(fileURLToPath(import.meta.url))
const root = dirname(fork)
const SITE = join(root, 'orca/docs/site/content/docs')
const OURS = join(fork, 'guides')
const CODE_HOST = 'https://github.com/Ellebam/ikarus/blob/main/'
const PICTURES = 'https://raw.githubusercontent.com/Ellebam/ikarus/main/'
const MADE = '.ikarus-guides.json'
const LIST = 'fork/guides/guides.json'
const read = (path) => JSON.parse(readFileSync(path, 'utf8'))
const settings = read(join(OURS, 'guides.json'))
const brand = read(join(fork, 'brand.json'))
const problems = []
const stop = (where, what) => problems.push(`${where}: ${what}`)

/** Every file below a folder that ends so, as a path from there. */
const files = (folder, ending) => !existsSync(folder) ? [] : readdirSync(folder, { recursive: true, withFileTypes: true })
  .filter((one) => one.isFile() && ending.test(one.name)).map((one) => join(one.parentPath, one.name).slice(folder.length + 1)).sort()
const name = (path) => path.replace(/\.mdx?$/, '')

// ---- Windows ----
const WINDOWS = /\b(Windows|WSL|PowerShell)\b/
/** A sentence or a point that is only about Windows. */
const only = (text) => ONLY.test(text) && !/macOS|Linux/.test(text)
const ONLY = /^(?:[-*] |<li>)?\s*\**(?:On |In |For )?(?:native )?(?:Windows|WSL|PowerShell)\b/
/** Half a sentence about Windows. What is left after this is true and short, and it stays. */
const HALF = [
  [/macOS, (?:Windows,? (and|or) Linux|Linux,? (and|or) Windows)/g, (_, one, two) => `macOS ${one ?? two} Linux`],
  [/Windows\s?(?:\/|and|or)\s?Linux|Linux\s?(?:\/|and|or)\s?Windows/g, 'Linux'],
  [/ \((?:on |including the )Windows\b[^()\n]*\)/g, ''],
  [/; on Windows, [^.;()\n]*(?=[.;])/g, ''],
  // An example for its shell in the middle of other code.
  [/^# PowerShell\n(?:(?!#|`).+\n)+/gm, '']
]
const SENTENCE = /(?<=[.!?][)*`]{0,3}) (?=[A-Z*[`])/

/** A page as its parts: code, headings, rows of a table, points of a list and paragraphs. Blank lines are parts too. */
function parts(text) {
  const out = []
  let fence = null
  for (const line of text.split('\n')) {
    const mark = line.match(/^\s*(`{3,}|~{3,})/)?.[1]
    const last = out.at(-1)
    if (fence) {
      last.text += `\n${line}`
      if (mark?.startsWith(fence) && line.trim() === mark) fence = null
    } else if (mark) {
      fence = mark
      out.push({ kind: 'code', text: line })
    } else if (!line.trim()) out.push({ kind: 'blank', text: line })
    else if (/^#{1,6} /.test(line)) out.push({ kind: 'heading', text: line, level: line.indexOf(' ') })
    else if (/^\s*\|/.test(line)) out.push({ kind: 'row', text: line })
    else if (/^\s*([-*]|\d+\.) |^\s*<li>/.test(line)) out.push({ kind: 'point', text: line })
    else if (last && (last.kind === 'point' || last.kind === 'text')) last.text += `\n${line}`
    else out.push({ kind: 'text', text: line })
  }
  return out
}

function withoutWindows(text) {
  for (const [from, to] of HALF) text = text.replace(from, to)
  const out = []
  let below = 0
  for (const part of parts(text)) {
    if (part.kind === 'heading') {
      if (below && part.level > below) continue
      below = WINDOWS.test(part.text) ? part.level : 0
    }
    if (below) continue
    if (part.kind === 'code' && /^\s*`+powershell/.test(part.text)) {
      // The sentence that leads to this code goes with it.
      while (out.at(-1)?.kind === 'blank') out.pop()
      if (out.at(-1)?.text.trimEnd().endsWith(':') && WINDOWS.test(out.at(-1).text)) out.pop()
      continue
    }
    if (part.kind === 'point' && only(part.text.trim())) continue
    if (part.kind === 'row' && WINDOWS.test(part.text.split('|')[1]) && !/macOS|Linux/.test(part.text.split('|')[1])) continue
    if ((part.kind === 'text' || part.kind === 'point') && WINDOWS.test(part.text)) {
      // What comes after such a sentence can speak of it, so it goes only from the end. Code after a colon needs its sentence.
      const all = part.text.split(SENTENCE)
      while (all.length && only(all.at(-1)) && !all.at(-1).trimEnd().endsWith(':')) all.pop()
      if (!all.length) continue
      part.text = all.join(' ')
    }
    out.push(part)
  }
  // Where a part went, one blank line is enough. Inside of code nothing changes.
  return out.filter((part, at) => part.kind !== 'blank' || out[at - 1]?.kind !== 'blank').map((part) => part.text).join('\n').trimEnd() + '\n'
}

// ---- Names ----
// What stays in the app stays here too, and fork/words.json says that.
const STAY = [...read(join(fork, 'words.json')).stay, ...settings.stay]
const needed = new Set()
for (const one of settings.stay) if (!one.reason) stop(LIST, `the word ${one.text ?? one.match} has no reason`)
/** Our own links hold names of pages and files, and the check of links looks at them. */
const LINK = /(?:\]\(|\bhref=")(?:\/docs|#)[^)"]*|https:\/\/(?:github|raw\.githubusercontent)\.com\/Ellebam\/ikarus\/[^\s)"]*/g
/** The folders, the links and the commands of the makers, and what they are called in our app. */
const OWN_WORDS = [
  [/~\/Library\/Application Support\/Orca\b/g, brand.folders.data.darwin],
  [/~\/\.config\/orca\b(?!-)/gi, brand.folders.data.linux],
  [/~\/\.orca\b(?!-)/g, brand.folders.user],
  [/~\/orca\/(?=workspaces|projects)/g, `~/${brand.folders.workspaces.split('/')[1]}/`],
  [/(?<![\w/])\.orca-remote\b/g, `.${brand.linkWord}-remote`],
  [/\bcom\.stablyai\.orca\b/g, brand.id],
  [/\borca:\/\//g, `${brand.linkWord}://`],
  [/(?<![\w./@:$%~-])orca(?:-ide)?(?![\w/@-]|[.:]\w)/g, brand.linkWord],
  [/(?<![A-Za-z0-9./@:$%~])Orca(?![\w/@]|[.:]\w)/g, brand.name]
]
const NAME = /[^\s`"'()[\]*]*(?:orca|stably|lovecast)[^\s`"'()[\]*]*/gi
const TOGETHER = /\bOrca[ \n]([A-Z]\w*)/g
/** Said of a service that nobody runs, in whatever form. */
const NOT_OURS = new RegExp(`\\b${brand.name}(?:'s)?[\\s*_\`-]+Cloud\\b`, 'i')

/** The text with our names. Each other place with an old name is a fault with its line in the source. Our own pages say it right from the start. */
function named(page, text, file, source, ours = false) {
  const held = []
  const hold = (found) => `\uE000${held.push(found) - 1}\uE001`
  text = text.replace(LINK, hold)
  for (const one of STAY) {
    if (one.pages && !one.pages.includes(page)) continue
    const before = held.length
    text = one.match ? text.replace(new RegExp(one.match, 'g'), hold) : text.replaceAll(one.text, hold)
    if (held.length > before) needed.add(one)
  }
  const back = (some) => {
    for (let at = held.length - 1; at >= 0; at--) some = some.replaceAll(`\uE000${at}\uE001`, () => held[at])
    return some
  }
  const fault = (word, why) => {
    const lines = source.split('\n').flatMap((line, at) => line.includes(word) ? [at + 1] : [])
    stop(lines.length ? `${file}:${lines.join(',')}` : `${LIST}, for ${page}`, `${why}: ${word}`)
  }
  for (const [pair, next] of new Map([...text.matchAll(TOGETHER)].map((one) => [one[0], one[1]]))) if (!settings.together.includes(next)) fault(pair, 'nobody decided about this name')
  if (!ours) for (const [from, to] of OWN_WORDS) text = text.replace(from, () => to)
  for (const word of new Set([...text.matchAll(NAME)].map((one) => back(one[0]).replace(/[.,:;]+$/, '')))) fault(word, 'an old name that is not on the list')
  text = back(text)
  if (NOT_OURS.test(text)) stop(file, `speaks of ${brand.name} Cloud, and there is no such service`)
  return text
}

// ---- Links ----
const slug = (text) => text.replace(/`|\*|\[([^\]]*)\]\([^)]*\)/g, '$1').trim().toLowerCase().replace(/[^\p{L}\p{N}\p{Pc}\s-]/gu, '').replace(/\s/g, '-')
function anchors(text) {
  const all = new Set([...text.matchAll(/\bid="([^"]+)"/g)].map((one) => one[1]))
  const times = new Map()
  for (const { kind, text: line, level } of parts(text)) {
    if (kind !== 'heading') continue
    const own = slug(line.slice(level + 1))
    const before = times.get(own) ?? 0
    times.set(own, before + 1)
    all.add(before ? `${own}-${before}` : own)
  }
  return all
}
const address = (path) => `/docs/${name(path)}`.replace(/\/index$/, '')

// ---- The pages ----
const pages = new Map()
const theirs = new Map(files(SITE, /\.mdx$/).map((path) => [path, readFileSync(join(SITE, path), 'utf8')]))
const known = (page) => theirs.has(`${page}.mdx`) || stop(LIST, `no page is called ${page}`)
for (const page of Object.keys(settings.leave)) known(page)
for (const edit of settings.edits) known(edit.page)

/** The words of a page below its head and its imports. */
const split = (text) => {
  const [head] = text.match(/^---\n[\s\S]*?\n---\n\s*(?:import .*\n\s*)*/) ?? ['']
  return [head, text.slice(head.length)]
}
/** The head once more, with each part of a page that the page really uses. */
function joined(head, body) {
  const used = ['Callout', 'ImagePlaceholder'].filter((one) => body.includes(`<${one}`))
  const front = head.replace(/^import .*\n\s*/gm, '').trimEnd()
  return `${front}\n\n${used.length ? `import { ${used.join(', ')} } from '@/components/docs/prose'\n\n` : ''}${body.trimStart()}`
}

const own = new Set(files(join(OURS, 'pages'), /\.mdx$/))
for (const page of new Set(settings.edits.map((edit) => edit.page))) if (own.has(`${page}.mdx`) || settings.leave[page]) stop(LIST, `changes the page ${page}, which is ours or left out`)
for (const [path, original] of theirs) {
  if (own.has(path) || settings.leave[name(path)]) continue
  let text = original
  for (const { page, from, to } of settings.edits) {
    if (`${page}.mdx` !== path) continue
    const times = text.split(from).length - 1
    if (times !== 1) stop(path, `holds ${JSON.stringify(from)} ${times} times and not once`)
    text = text.replace(from, () => to)
  }
  const [head, body] = split(withoutWindows(text))
  // The pictures and films show the app of the makers and come from their address.
  const shown = `${body.replace(/<ImagePlaceholder\b[\s\S]*?\/>\n*/g, '').trimEnd()}\n`
  const file = `orca/docs/site/content/docs/${path}`
  // These pages become part of a program, so what is no plain text needs a look first.
  const words = parts(shown).filter((part) => part.kind !== 'code').map((part) => part.text).join('\n').replace(/`[^`\n]*`/g, '')
  for (const [found] of words.matchAll(/^(?:import|export)\b.*|<(?!Callout\b)[A-Z]\w*/gm)) stop(path, `holds a part that nobody decided about: ${found}`)
  const [top, rest] = [head, shown].map((one) => named(name(path), one, file, original))
  const block = join(OURS, 'blocks', path)
  const front = existsSync(block) && readFileSync(block, 'utf8')
  pages.set(path, joined(top, front ? `${named(name(path), front, `fork/guides/blocks/${path}`, front, true).trim()}\n\n${rest}` : rest))
}
for (const path of own) {
  const text = readFileSync(join(OURS, 'pages', path), 'utf8')
  pages.set(path, named(name(path), text, `fork/guides/pages/${path}`, text, true))
}
for (const path of files(join(OURS, 'blocks'), /\.mdx$/)) if (!theirs.has(path) || !pages.has(path) || own.has(path)) stop(`fork/guides/blocks/${path}`, 'stands in front of no page')

for (const page of settings.docs) {
  const text = readFileSync(join(root, 'docs', `${page}.md`), 'utf8')
  const [, title, body] = text.match(/^# (.+)\n\s*([\s\S]*)$/) ?? []
  if (!title) {
    stop(`docs/${page}.md`, 'has no title')
    continue
  }
  const led = body.replace(/\]\((?![a-z][a-z+.-]*:|#|\/)([^)#\s]+)(#[^)\s]*)?\)/gi, (_, to, part = '') => {
    const file = posix.normalize(`docs/${to}`)
    const taken = file.match(/^docs\/([\w-]+)\.md$/)?.[1]
    return settings.docs.includes(taken) ? `](/docs/ikarus/${taken}${part})` : `](${CODE_HOST}${file}${part})`
  }).replace(/\b(src|srcset)="(\.\.\/[^"]+)"/g, (_, key, to) => `${key}="${PICTURES}${posix.normalize(`docs/${to}`)}"`)
  pages.set(`ikarus/${page}.md`, named(`ikarus/${page}`, `---\ntitle: ${JSON.stringify(title)}\n---\n\n${led}`, `docs/${page}.md`, text))
}

const places = new Map([...pages].map(([path, text]) => [address(path), anchors(text)]))
const before = new Map([...theirs].map(([path, text]) => [address(path), anchors(text)]))
for (const [path, text] of pages) {
  const ours = own.has(path) || path.startsWith('ikarus/')
  const led = (some) => some.replace(/\[([^[\]]*)\]\((\/docs(?:\/[^)#\s]*)?|(?=#))(?:#([^)\s]*))?\)/g, (link, words, to, part) => {
    const page = to || address(path)
    if (places.has(page) && (!part || places.get(page).has(part))) return link
    const renamed = part?.replace(/orca(-ide)?/g, brand.linkWord)
    if (places.get(page)?.has(renamed)) return `[${words}](${to}#${renamed})`
    // It led somewhere in the pages of the makers, so what it led to was left out on purpose. A page of ours has to say so itself.
    if (!ours && !own.has(`${page.slice(6) || 'index'}.mdx`) && before.has(page) && (!part || before.get(page).has(part))) return words
    stop(path, `leads to ${page}${part ? `#${part}` : ''}, which is not there`)
    return link
  })
  pages.set(path, parts(text).map((part) => part.kind === 'code' ? part.text : led(part.text)).join('\n'))
}

// ---- The menu ----
for (const path of files(SITE, /^meta\.json$/)) {
  const menu = JSON.parse(readFileSync(join(SITE, path), 'utf8'))
  const folder = dirname(path) === '.' ? '' : `${dirname(path)}/`
  const has = (one) => /^(---|\.\.\.)/.test(one) || [...pages.keys()].some((page) => name(page) === folder + one || page.startsWith(`${folder}${one}/`))
  menu.pages = menu.pages.filter(has)
  const source = readFileSync(join(SITE, path), 'utf8')
  const say = (text) => named(`${folder}meta`, text, `orca/docs/site/content/docs/${path}`, source)
  if (menu.title) menu.title = say(menu.title)
  menu.pages = menu.pages.map((one) => one.startsWith('---') ? say(one) : one)
  const at = folder ? -1 : menu.pages.indexOf(settings.after)
  if (!folder && at < 0) stop(LIST, `the menu has no page ${settings.after}`)
  if (!folder && settings.docs.length) menu.pages.splice(at + 1, 0, 'ikarus')
  pages.set(path, `${JSON.stringify(menu, null, 2)}\n`)
}
if (settings.docs.length) pages.set('ikarus/meta.json', `${JSON.stringify({ title: 'Ikarus', pages: settings.docs }, null, 2)}\n`)

for (const one of settings.stay) if (!needed.has(one)) stop(LIST, `no page needs the word ${one.text ?? one.match}`)

// ---- The folder ----
const out = process.argv[2] && resolve(process.argv[2])
if (!out) {
  console.error('node fork/guides.mjs <folder>')
  process.exit(2)
}
const there = existsSync(out) ? readdirSync(out, { recursive: true, withFileTypes: true }) : []
const list = join(out, MADE)
if (there.length && !existsSync(list)) stop(out, 'is not empty and was not made by this program')
if (there.some((one) => one.isSymbolicLink())) stop(out, 'holds a link, and a page could end up somewhere else')
let old = []
if (!problems.length && existsSync(list)) {
  old = JSON.parse(readFileSync(list, 'utf8'))
  if (!Array.isArray(old) || !old.every((path) => /^[\w-]+(\/[\w-]+)*\.(mdx?|json)$/.test(path))) stop(list, 'names something that is no page')
}
if (problems.length) {
  for (const problem of problems) console.error(problem)
  console.error(`${problems.length} faults, nothing was written`)
  process.exit(1)
}
const count = pages.size
const now = [...pages.keys()].sort()
let written = 0
const save = (path, text) => {
  if (existsSync(path) && readFileSync(path, 'utf8') === text) return false
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, text)
  return true
}
// The list comes first, so a build that is stopped in the middle still knows its own pages.
save(list, `${JSON.stringify([...new Set([...old, ...now])].sort(), null, 2)}\n`)
for (const [path, text] of pages) if (save(join(out, path), text)) written++
const gone = old.filter((path) => !pages.has(path) && existsSync(join(out, path)))
for (const path of gone) rmSync(join(out, path))
save(list, `${JSON.stringify(now, null, 2)}\n`)
console.log(`${now.filter((path) => !path.endsWith('.json')).length} pages, ${written} written, ${gone.length} removed`)
