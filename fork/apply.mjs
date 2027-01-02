// Puts our changes into a clean release of Orca: node fork/apply.mjs <folder of the release>
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, statSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const fork = dirname(fileURLToPath(import.meta.url))
const brand = JSON.parse(readFileSync(join(fork, 'brand.json'), 'utf8'))

// The words a change may use, all from brand.json.
const words = {
  name: brand.name,
  id: brand.id,
  link: brand.linkWord,
  data: brand.innerName,
  port: String(brand.port),
  user: brand.folders.user.replace('~/', ''),
  home: brand.folders.workspaces.split('/')[1]
}

function fill(text) {
  return text.replace(/%([a-z]+)%/g, (_, word) => {
    if (!(word in words)) throw new Error(`unknown word ${word}`)
    return words[word]
  })
}

function find(lines, block) {
  const at = []
  for (let i = 0; i + block.length <= lines.length; i++) {
    if (block.every((line, n) => lines[i + n].trim() === line.trim())) at.push(i)
  }
  return at
}

function change(seam, content) {
  if (seam.line.includes('\n')) throw new Error('a change stands at one line')
  const lines = content.split('\n')
  const ours = [seam.text].flat().map(fill)
  const [wanted, total] = seam.hit ?? [1, 1]
  const at = find(lines, [seam.line])
  if (find(lines, ours).length > 0 && (ours.some((l) => l.trim() === seam.line.trim()) || at.length === total - 1)) {
    return content
  }
  if (at.length !== total) throw new Error(`its line stands ${at.length} times in ${seam.file}, expected ${total}`)
  const place = at[wanted - 1]
  const indent = lines[place].match(/^\s*/)[0]
  lines.splice(place, 1, ...ours.map((line) => (line ? indent + line : line)))
  return lines.join('\n')
}

function files(folder, below = '') {
  if (!existsSync(folder)) return []
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(below, entry.name)
    return entry.isDirectory() ? files(join(folder, entry.name), path) : [path]
  })
}

/** The hidden folders of a home and the variables for folders that this release names, so nobody keeps a list of agents. */
function namesOfOrca(tree) {
  const folders = new Set()
  const variables = new Set()
  for (const path of files(join(tree, 'src'))) {
    if (!/\.(ts|tsx|cjs|mjs|js)$/.test(path) || /\.test\.|fixture|(^|\/)(ikarus|node_modules)\//.test(path)) continue
    if (!statSync(join(tree, 'src', path)).isFile()) continue
    const text = readFileSync(join(tree, 'src', path), 'utf8')
    for (const [, name] of text.matchAll(/(?:~|HOME\}?|[hH]ome\w*(?:\(\))?\}?)['"`]?\s*(?:,\s*['"`]|[\\/]+)(\.[a-z][\w-]*)/g)) folders.add(name)
    for (const [name] of text.matchAll(/\b[A-Z][A-Z0-9]*(?:_[A-Z0-9]+)*_(?:HOME|CONFIG_DIR|DATA_DIR|STATE_DIR|PATH_ROOT|CONFIG(?:_[A-Z]+)?)\b/g)) variables.add(name)
  }
  const list = (names) => JSON.stringify([...names].sort())
  return `// What the release names in its source.\nexport const NAMES_OF_ORCA = {\n  folders: ${list(folders)},\n  variables: ${list(variables)}\n} as const\n`
}

function main() {
  const tree = resolve(process.argv[2] ?? '')
  if (!process.argv[2] || !existsSync(tree)) throw new Error('usage: node fork/apply.mjs <folder of the release>')
  // orca.lock stands beside the release in this repository. The build of the server has a copy beside fork/ without it.
  const untouched = join(fork, '../orca')
  if (existsSync(join(fork, '../orca.lock')) && existsSync(untouched) && realpathSync(tree) === realpathSync(untouched)) {
    throw new Error('orca/ holds the release as its makers ship it, give a copy outside this repository')
  }
  const changed = new Map()
  const problems = []
  const seams = files(join(fork, 'seam')).filter((path) => path.endsWith('.json')).sort()
  for (const path of seams) {
    try {
      const seam = JSON.parse(readFileSync(join(fork, 'seam', path), 'utf8'))
      for (const key of ['file', 'line', 'text', 'reason', 'test']) {
        if (!seam[key]?.length) throw new Error(`${key} is missing`)
      }
      const before = changed.get(seam.file) ?? readFileSync(join(tree, seam.file), 'utf8')
      changed.set(seam.file, change(seam, before))
    } catch (error) {
      problems.push(`${path.replace(/\.json$/, '')}: ${error.message}`)
    }
  }
  const own = files(join(fork, 'own'))
  for (const path of own) {
    if (!path.split(/[\\/]/).includes('ikarus')) problems.push(`${path}: our files stand in a folder named ikarus`)
  }
  const { calls } = JSON.parse(readFileSync(join(fork, 'calls.json'), 'utf8'))
  if (problems.length > 0) throw new Error(problems.join('\n'))

  for (const [file, content] of changed) writeFileSync(join(tree, file), content)
  for (const path of own) {
    mkdirSync(dirname(join(tree, path)), { recursive: true })
    cpSync(join(fork, 'own', path), join(tree, path))
  }
  mkdirSync(join(tree, 'src/shared/ikarus'), { recursive: true })
  writeFileSync(
    join(tree, 'src/shared/ikarus/brand.ts'),
    `// Made from fork/brand.json.\nexport const BRAND = ${JSON.stringify(brand, null, 2)} as const
${namesOfOrca(tree)}`
  )
  const off = calls.filter((call) => call.word === 'off' && !call.closed).flatMap((call) => call.to)
  const ours = Object.fromEntries(calls.filter((call) => call.word === 'ours').map((call) => [call.variable, `https://${call.to[0]}`]))
  writeFileSync(join(tree, 'src/shared/ikarus/calls.ts'), `// Made from fork/calls.json.\nexport const OFF = ${JSON.stringify(off, null, 2)} as const\nexport const OURS: Record<string, string> = ${JSON.stringify(ours, null, 2)}\n`)
  console.log(`${seams.length} changes in ${changed.size} files and ${own.length} files of ours`)
}

try {
  main()
} catch (error) {
  console.error(error.message)
  process.exitCode = 1
}
