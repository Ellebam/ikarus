// Changes the visible word Orca into our name: node fork/names.mjs <folder of the release, with its dependencies> [--check]
// Only text that a person reads changes. What stays is in fork/words.json, each with its reason.
// A word that the rules below cannot decide and that is not in the list stops the build, and then no file is changed.
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const fork = dirname(fileURLToPath(import.meta.url))
const { name } = JSON.parse(readFileSync(join(fork, 'brand.json'), 'utf8'))
const words = JSON.parse(readFileSync(join(fork, 'words.json'), 'utf8'))

const PLACES = ['src', 'mobile/src', 'mobile/app', 'mobile/web-entry', 'mobile/locales', 'mobile/modules', 'mobile/packages', 'native', 'resources', 'config']
const SKIP = /(^|\/)(node_modules|target|\.build|__[^/]+__|Tests|tests?|testing|fixtures?|generated|ikarus)(\/|$)|\.(test|spec|fixture|generated)\.|[-.](test-)?fixtures?\.|test-support|test-harness/
const CODE = /\.(tsx?|mts|cts|mjs|cjs|js)$/
const NATIVE = /\.(swift|rs|m|mm|c|h|py)$/
const LOCALE = /(^|\/)(locales|i18n)\/[^/]+\.json$|-word-table\.json$/
const TEXT = /\.(json|html|plist|sh|ps1|cmd|xml|strings|kt|java|cc|podspec|manifest|nsh|desktop)$|\/bin\/[\w-]+$/
const COMMENT = /^\s*(\/\/|\/?\*|#(?![!"])|;|rem )/i
/** The scripts that build the app hold names of files, and only these hold texts that the system shows. */
const BUILD = ['config/electron-builder.config.cjs', 'config/scripts/desktop-distribution/macos/macos-folder-usage-descriptions.cjs', 'config/scripts/native-build/macos/build-computer-macos.mjs']
// In a source file the letter of \n stands right before the word and is no part of it.
const WORD = /(?:(?<!\w)|(?<=\\[nrt]))(Orca|Stably|Lovecast|STABLY|LOVECAST)(?!\w)/g
// Other forms of the names. In a text that only a person reads, each of them changes or stops the build.
const FORM = /(?<![\w./@:$-])(?:(?:Orca|ORCA|Stably|STABLY|Lovecast|LOVECAST)[A-Za-z0-9]+|ORCA)(?![\w./-])/g
// Part of a name that programs use: a file, an address, a header or a variable.
const ADDRESS = /\b[a-z][a-z+.-]*:\/\/(?!-)[^\s"'<>)]+/gi
const JOINED_BEFORE = /[/\\_@$#.]$|\bX-$|(?<!\b[Nn]on)-$/
const JOINED_AFTER = /^([/_@#]|\\(?!["'`nrt])|[.:](?=\w)|-[\w.-]*\.[a-zA-Z]{2,})/
const SEEN = new Set(['aria-label', 'alt', 'title', 'placeholder', 'label', 'tooltip', 'description'])
const SAID = new Set(['t', 'translate', 'translateMain', 'translateMobile'])
const COMPARES = new Set(['includes', 'startsWith', 'endsWith', 'indexOf', 'lastIndexOf', 'split', 'replace', 'replaceAll', 'match', 'matchAll', 'test', 'search', 'has', 'localeCompare'])

const used = new Set()
const problems = []
const changes = new Map()

function files(root, place) {
  let entries
  try {
    entries = readdirSync(join(root, place), { withFileTypes: true })
  } catch {
    return []
  }
  return entries.flatMap((entry) => {
    const path = `${place}/${entry.name}`
    if (SKIP.test(path)) return []
    return entry.isDirectory() ? files(root, path) : entry.isFile() ? [path] : []
  })
}

/** The entries of a list that this text holds. An entry with files counts only in those. */
const listed = (list, path, text) => {
  const found = list.filter((entry) => text.includes(entry.text) && (entry.files?.includes(path) ?? true))
  for (const entry of found) used.add(entry)
  return found
}
/** Names of our own programs inside the app. They change in every kind of file, so that all sides agree. */
function everywhere(text) {
  for (const [from, to] of Object.entries(words.everywhere)) {
    if (!text.includes(from)) continue
    used.add(from)
    text = text.replaceAll(from, to)
  }
  return text
}
const spans = (text, entries) => entries.flatMap((entry) => {
  const out = []
  for (let at = text.indexOf(entry.text); at >= 0; at = text.indexOf(entry.text, at + 1)) out.push([at, at + entry.text.length])
  return out
})

/** The name in capitals, and as the owner of something in German. Any other form is new to us. */
function forms(path, line, text) {
  return text.replace(FORM, (word) => {
    if (word === 'ORCA') return name.toUpperCase()
    if (word === 'Orcas' && path.endsWith('/de.json')) return `${name}’`
    stop(path, line, `a new form of a name of the makers: ${short(text)}`)
    return word
  })
}

/** Turkish endings follow the last sounds of the name, and so does the Spanish word for and. */
const TURKISH = { 'yı': 'u', 'sı': 'u', 'nın': 'un', ya: 'a', da: 'ta', dan: 'tan', daki: 'taki', 'sında': 'unda', 'nızın': 'unuzun' }
function sounds(path, line, text) {
  if (path.endsWith('/es.json')) return text.replace(new RegExp(`(?<!\\p{L})([yY])(?= ${name}(?!\\p{L}))`, 'gu'), (word) => (word === 'y' ? 'e' : 'E'))
  if (!path.endsWith('/tr.json')) return text
  return text.replace(new RegExp(`(?<=${name}['’])\\p{L}+`, 'gu'), (ending) => {
    if (TURKISH[ending]) return TURKISH[ending]
    if (!Object.values(TURKISH).includes(ending)) stop(path, line, `a Turkish ending that fork/names.mjs does not know: ${short(text)}`)
    return ending
  })
}

/** One text of one file. `kind` says who reads it: seen, text, compared or key. `whole` is the text with the parts around it. */
function decide(path, line, text, kind, whole = text) {
  if (kind === 'key') return text
  if (kind === 'seen') text = forms(path, line, text)
  if (!new RegExp(WORD).test(text)) return text
  text = everywhere(text)
  const plain = kind === 'compared' ? text.replace(/\\(.)/g, '$1') : text
  const alone = () => {
    for (const [what, result] of [['change', name], ['stay', null]]) {
      if (!Object.values(words.alone[what]).flat().includes(path)) continue
      used.add(`${what} ${path}`)
      return result ?? 'Orca'
    }
    return null
  }
  const kept = (where) => {
    const spared = [...spans(where, listed(words.stay, path, where)), ...Array.from(where.matchAll(ADDRESS), (m) => [m.index, m.index + m[0].length])]
    return (word, at) => spared.some(([from, to]) => at >= from && at < to) || (JOINED_BEFORE.test(where.slice(0, at)) && !(kind === 'seen' && /(?<!\bX)-$/.test(where.slice(0, at)))) || JOINED_AFTER.test(where.slice(at + word.length))
  }
  if (kind === 'compared') {
    const marks = spans(plain, listed(words.compared, path, plain))
    const stays = kept(plain)
    const open = [...plain.matchAll(WORD)].filter((m) => !stays(m[0], m.index) && !marks.some(([from, to]) => m.index >= from && m.index < to))
    if (open.length === 0) return text
    const word = plain === 'Orca' ? alone() : null
    if (word === null) stop(path, line, `this text is compared by a program and not listed: ${short(plain)}`)
    return word ?? text
  }
  // A translation or a label is made and shown in one place, so no other program compares it.
  if (kind !== 'seen' && listed(words.compared, path, whole).length > 0) return text
  const stays = kept(text)
  return text.replace(WORD, (word, _, at) => {
    if (stays(word, at)) return word
    if (word !== 'Orca') {
      stop(path, line, `a name of the makers is not listed: ${short(text)}`)
      return word
    }
    // A sentence has a space or a part that the program fills in. One word alone may be a name for a program.
    if (kind === 'seen' || /\S/.test(whole.replace(word, '')) && /\s|[^\x00-\x7f]/.test(whole.trim())) return name
    const one = alone()
    if (one === null) stop(path, line, 'the word stands alone, so it may be a name for a program. Say in fork/words.json what it is')
    return one ?? word
  })
}
/** `line` may be a function, because counting lines is slow and only a problem needs it. */
const stop = (path, line, why) => problems.push(`${path}:${typeof line === 'function' ? line() : line}: ${why}`)
const short = (text) => JSON.stringify(text.replace(/\s+/g, ' ').trim().slice(0, 100))

const plugins = (path) => (/\.(tsx|js|mjs|cjs)$/.test(path) ? ['typescript', 'jsx', 'decorators-legacy'] : ['typescript', 'decorators-legacy'])
function read(parse, path, text) {
  try {
    return parse(text, { sourceType: 'unambiguous', plugins: plugins(path), attachComment: false, allowUndeclaredExports: true, errorRecovery: true }).program
  } catch (error) {
    throw new Error(`${path} cannot be read as a program: ${error.message}`, { cause: error })
  }
}
/** Calls `see` with each part, the part around it, and a function that gives all parts around it from the inside out. */
function walk(program, see) {
  const around = []
  const parents = () => around.toReversed()
  const go = (node) => {
    see(node, around.at(-1), parents)
    around.push(node)
    for (const key of Object.keys(node)) {
      const value = node[key]
      if (value === null || typeof value !== 'object' || key === 'loc' || key === 'extra') continue
      if (Array.isArray(value)) {
        for (const child of value) if (typeof child?.type === 'string') go(child)
      } else if (typeof value.type === 'string') go(value)
    }
    around.pop()
  }
  go(program)
}
const textOf = (node) => (node.type === 'TemplateLiteral' ? node.quasis.map((part) => part.value.raw).join('1') : node.value)
/** The values that a comparison reads: both sides of ===, the receiver is left out, the words of a case. */
function compared(node, parent) {
  if (parent?.type === 'BinaryExpression') return /^[!=]==?$/.test(parent.operator)
  if (parent?.type === 'SwitchCase') return parent.test === node
  if (parent?.type === 'CallExpression' || parent?.type === 'OptionalCallExpression') {
    const call = parent.callee
    return /MemberExpression$/.test(call.type) && parent.arguments[0] === node && COMPARES.has(call.property.name)
  }
  return parent?.type === 'NewExpression' && parent.callee.name === 'RegExp'
}

const fieldOf = (node) => (node.type === 'MemberExpression' && !node.computed && node.object.type === 'Identifier' ? `${node.object.name}.${node.property.name}` : null)
/** The constant that holds a text, or its field: MARK, MARKS.first. A text deeper inside is data that no program compares by this name. */
function constantOf(parents) {
  const at = parents.findIndex((one) => one.type === 'VariableDeclarator')
  const inside = parents.slice(0, at).filter((one) => !/^(ArrayExpression|TemplateLiteral|BinaryExpression|TS(As|Satisfies)Expression)$/.test(one.type) && !(one.type === 'NewExpression' && ['Set', 'RegExp'].includes(one.callee.name)))
  if (at < 0 || !parents[at].id.name) return null
  if (inside.length === 0) return { name: parents[at].id.name }
  if (inside.length !== 2 || inside[0].type !== 'ObjectProperty' || parents.slice(0, at).some((one) => one.type === 'ArrayExpression')) return null
  return { name: `${parents[at].id.name}.${inside[0].key.name ?? inside[0].key.value}` }
}
const ASKS = new Set(['includes', 'has', 'some', 'find', 'every', 'test', 'exec'])
/** The constants with the word that some program compares with. An exported one is looked up by its name, because it crosses files. */
function comparedConstants(all, parsed) {
  const made = []
  const seen = (program, wanted) => {
    const names = new Set()
    walk(program, (node, parent) => {
      const field = fieldOf(node)
      if (field && wanted.has(field) && compared(node, parent)) names.add(field)
      if (node.type !== 'Identifier' || !wanted.has(node.name)) return
      // A list of texts that is asked itself: MARKS.includes(x), MARKS.some(...)
      const asked = /MemberExpression$/.test(parent?.type) && parent.object === node && ASKS.has(parent.property.name)
      if (asked || compared(node, parent)) names.add(node.name)
    })
    return names
  }
  const found = new Set()
  for (const path of all.keys()) {
    if (!CODE.test(path) || (path.startsWith('config/') && !BUILD.includes(path)) || !new RegExp(WORD).test(all.get(path))) continue
    const program = parsed(path)
    const own = new Set()
    walk(program, (node, _, around) => {
      if (!['StringLiteral', 'TemplateElement'].includes(node.type)) return
      if (!new RegExp(WORD).test(node.type === 'StringLiteral' ? node.value : node.value.raw)) return
      const parents = around()
      const constant = constantOf(parents)
      if (!constant) return
      own.add(constant.name)
      const base = constant.name.split('.')[0]
      if (new RegExp(`export (const|let) ${base}\\b|export \\{[^}]*\\b${base}\\b`).test(all.get(path))) made.push([path, constant.name])
    })
    for (const constant of seen(program, own)) found.add(`${path} ${constant}`)
  }
  const wanted = new Set(made.map(([, constant]) => constant))
  if (wanted.size === 0) return found
  // Reading a file as a program is slow, so only those are read where the name stands beside a comparison.
  const any = `(${[...new Set([...wanted].map((one) => one.split('.')[0]))].join('|')})\\b`
  const mention = new RegExp(`([!=]==?|\\bcase|\\()\\s*${any}|\\b${any}[\\w.]*\\s*([!=]==?|\\??\\.\\s*(${[...ASKS].join('|')})\\b)`)
  const across = new Set()
  for (const [path, text] of all) if (CODE.test(path) && mention.test(text)) for (const constant of seen(parsed(path), wanted)) across.add(constant)
  for (const [path, constant] of made) if (across.has(constant)) found.add(`${path} ${constant}`)
  return found
}

function kindOf(path, node, parents, constants) {
  const [parent, above] = parents
  if (node.type === 'JSXText') return 'seen'
  if (node.type === 'RegExpLiteral') return 'compared'
  if (!parent) return 'text'
  if (/^(Import|Export)/.test(parent.type) || parent.type === 'TSLiteralType' || parent.type === 'TSExternalModuleReference') return 'key'
  if (/^(Object|Class|TS)\w*(Property|Method|Signature|Member)$/.test(parent.type) && parent.key === node) return 'key'
  if (/MemberExpression$/.test(parent.type) && parent.property === node) return 'key'
  if (compared(node, parent)) return 'compared'
  if (constants.has(`${path} ${constantOf(parents)?.name}`)) return 'compared'
  if (parent.type === 'JSXAttribute' && SEEN.has(parent.name.name)) return 'seen'
  if (parent.type === 'JSXExpressionContainer' && above?.type === 'JSXAttribute' && SEEN.has(above.name.name)) return 'seen'
  if (parent.type === 'CallExpression' && SAID.has(parent.callee.name) && parent.arguments[1] === node) return 'seen'
  return 'text'
}

function code(path, text, program, constants) {
  const patches = []
  const put = (from, to, line, kind, whole) => {
    const old = text.slice(from, to)
    const fresh = decide(path, line, old, kind, whole)
    if (fresh !== old) patches.push([from, to, fresh])
  }
  walk(program, (node, _, around) => {
    if (!/^(TemplateLiteral|StringLiteral|JSXText|RegExpLiteral)$/.test(node.type)) return
    const parents = around()
    if (node.type === 'TemplateLiteral') {
      const kind = kindOf(path, node, parents, constants)
      for (const part of node.quasis) put(part.start, part.end, part.loc.start.line, kind, textOf(node) || ' ')
    } else if (node.type === 'StringLiteral' || node.type === 'JSXText') {
      const quote = node.type === 'StringLiteral' ? 1 : 0
      put(node.start + quote, node.end - quote, node.loc.start.line, kindOf(path, node, parents, constants))
    } else if (node.type === 'RegExpLiteral') {
      put(node.start + 1, node.start + 1 + node.pattern.length, node.loc.start.line, 'compared')
    }
  })
  for (const [from, to, fresh] of patches.sort(([a], [b]) => b - a)) text = text.slice(0, from) + fresh + text.slice(to)
  return text
}

const lineOf = (text, at) => text.slice(0, at).split('\n').length
/** Texts between quotes in the languages of the helpers. A line that is only a comment is no text. */
function native(path, text) {
  return text.split('\n').map((line, i) => {
    if (COMMENT.test(line)) return line
    return line.replace(/"((?:[^"\\]|\\.)*)"/g, (_, inner, at) => `"${decide(path, i + 1, inner, /[!=]=\s*$|contains\($|hasPrefix\($|starts_with\($/.test(line.slice(0, at)) ? 'compared' : 'text')}"`)
  }).join('\n')
}
function locale(path, text) {
  return text.replace(/("(?:[^"\\]|\\.)*"\s*:\s*")((?:[^"\\]|\\.)*)"/g, (_, key, value, at) => {
    const line = () => lineOf(text, at)
    return `${key}${sounds(path, line, decide(path, line, value, 'seen'))}"`
  })
}
/** Every other kind of file, line by line. */
const lines = (path, text) => text.split('\n').map((line, i) => (COMMENT.test(line) ? line : decide(path, i + 1, line, 'text'))).join('\n')
function html(path, text) {
  return text.replace(/<!--[^]*?-->|<(script|style)\b[^]*?<\/\1>|[^<>]+|<[^>]*>/gi, (part, _, at) => (part.startsWith('<') ? part : decide(path, () => lineOf(text, at), part, 'seen')))
}

function main() {
  const root = resolve(process.argv[2] ?? '')
  if (!process.argv[2] || !existsSync(join(root, 'package.json'))) throw new Error('usage: node fork/names.mjs <folder of the release> [--check]')
  // The build of the phone app installs only its own packages, and there the parser lies one floor deeper.
  const from = ['package.json', 'mobile/node_modules/.pnpm/package.json'].map((place) => createRequire(join(root, place)))
  const load = from.find((one) => {
    try {
      return one.resolve('@babel/parser')
    } catch {
      return false
    }
  })
  if (!load) throw new Error('install the packages of the release or of its phone app first, the parser for the code is missing')
  const { parse } = load('@babel/parser')
  const left = (path) => words.files.find((entry) => path === entry.path || path.startsWith(`${entry.path}/`))
  const all = new Map()
  for (const path of PLACES.flatMap((place) => files(root, place))) {
    if (!(CODE.test(path) || NATIVE.test(path) || LOCALE.test(path) || TEXT.test(path))) continue
    all.set(path, readFileSync(join(root, path), 'utf8'))
  }
  const parsed = (path) => read(parse, path, all.get(path))
  const constants = comparedConstants(all, parsed)
  for (const [path, text] of all) {
    const whole = left(path)
    if (whole) {
      used.add(whole)
      continue
    }
    let fresh = text
    if (path.startsWith('config/') && !BUILD.includes(path)) fresh = text
    else if (CODE.test(path)) fresh = /orca|stably|lovecast/i.test(text) ? code(path, text, parsed(path), constants) : text
    else if (NATIVE.test(path)) fresh = native(path, text)
    else if (LOCALE.test(path)) fresh = locale(path, text)
    else if (path.endsWith('.html')) fresh = html(path, text)
    else if (!path.endsWith('package.json')) fresh = lines(path, text)
    fresh = everywhere(fresh)
    if (fresh !== text) changes.set(path, fresh)
  }
  const check = process.argv[3] === '--check'
  const entries = [
    ...Object.keys(words.everywhere).map((from) => [from, from]),
    ...[...words.stay, ...words.compared].map((entry) => [entry, entry.text]),
    ...words.files.map((entry) => [entry, entry.path]),
    ...['change', 'stay'].flatMap((what) => Object.values(words.alone[what]).flat().map((path) => [`${what} ${path}`, path]))
  ].filter(([key]) => !used.has(key))
  // A name for everywhere is found only in the first run, so only that one can say that nothing uses such an entry.
  const first = !check && Object.keys(words.everywhere).some((from) => used.has(from))
  for (const [key, label] of entries) if (first || typeof key !== 'string') problems.push(`${label}: nothing uses this entry of fork/words.json any more, take it off`)
  if (problems.length > 0) throw new Error(`${problems.length} places are undecided\n${problems.join('\n')}`)
  if (!check) for (const [path, text] of changes) writeFileSync(join(root, path), text)
  else if (changes.size > 0) throw new Error(`${changes.size} files still wait for the change, first ${[...changes.keys()][0]}`)
  console.log(`${changes.size} files of ${all.size} changed to ${name}`)
}
try {
  main()
} catch (error) {
  console.error(error.message)
  process.exitCode = 1
}
