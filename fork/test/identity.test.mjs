// Looks for names of Orca that our change left in the release: IKARUS_TREE=<changed release> node --test fork/test/identity.test.mjs
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import path from 'node:path'
import test from 'node:test'

const tree = process.env.IKARUS_TREE
const NAMES = [
  /com\.stablyai/,
  /\/tmp\/\.?orca/i,
  /\.orca-remote/,
  /['"`]orca-ssh/,
  /(home|HOME|appData|[cC]onfigHome|XDG_CONFIG_HOME|Application Support|\.config|Library|xdg)\b.*['"`/\\]\.?[oO]rca(-dev)?(['"`/\\]|$)/,
  /(tmpdir\(\)|getPath\(['"]temp['"]\)), ['"`]orca/
]
const WHERE = ['src', 'native', 'resources', 'config/electron-builder.config.cjs']
const SKIP = /(^|\/)(node_modules|target|\.build|locales|__tests__|__fixtures__|Tests|tests?|testing|playground|[\w-]+-eval|ikarus)(\/|$)|\.(test|spec|fixture)\.|-(test-)?fixtures?\.|test-support|\.(md|png|icns|ico|svg|lock)$/i
// The name often stands in a constant, far from the folder for all programs that the same file works in.
const CONSTANT = /const \w+(: string)? = ['"`]\.?orca-/
const FOR_ALL = /tmpdir\(|getPath\(['"]temp['"]\)|[tT]emp(Staging)?Root/
const COMMENT = /^\s*(\/\/|\/?\*|#|<!--)|^\s*\/\*\*/

// A name with a random part never meets the one of Orca.
const RANDOM = /mkdtemp|randomUUID|\$\{(nonce|token)\}/
// Reason and its files. Every other place is a fault.
const REASONS = JSON.parse(readFileSync(new URL('identity-allowed.json', import.meta.url), 'utf8'))
const ALLOWED = Object.values(REASONS).flat()

function* files(place) {
  if (SKIP.test(place)) return
  let entries
  try {
    entries = readdirSync(path.join(tree, place), { withFileTypes: true })
  } catch {
    return yield place
  }
  for (const entry of entries) {
    const inner = `${place}/${entry.name}`
    if (entry.isDirectory()) yield* files(inner)
    else if (entry.isFile() && !SKIP.test(inner)) yield inner
  }
}

test('no name or folder of Orca is left in the changed release', { skip: tree ? false : 'needs IKARUS_TREE' }, () => {
  const left = new Map()
  let read = 0
  for (const where of WHERE) {
    for (const file of files(where)) {
      const text = readFileSync(path.join(tree, file), 'utf8')
      read++
      if (!/orca|stablyai/i.test(text)) continue
      const names = FOR_ALL.test(text) ? [...NAMES, CONSTANT] : NAMES
      text.split('\n').forEach((line, i) => {
        const code = line.replace(/\s\/\/ .*$/, '')
        if (!COMMENT.test(line) && !RANDOM.test(code) && names.some((name) => name.test(code))) left.set(file, [...(left.get(file) ?? []), i + 1])
      })
    }
  }
  assert.ok(read > 5000, `only ${read} files read, this is not the whole release`)
  const unknown = [...left].filter(([file]) => !ALLOWED.includes(file)).map(([file, lines]) => `${file}:${lines.join(',')}`)
  assert.deepEqual(unknown, [], 'these places still name Orca')
  assert.deepEqual(ALLOWED.filter((file) => !left.has(file)), [], 'these allowed places are gone, take them off the list')
})

test('no place waits for a later part', () => {
  assert.deepEqual(Object.keys(REASONS).filter((reason) => /\bopen\b|\btodo\b|\blater\b|\buntil\b/i.test(reason)), [])
  assert.equal(new Set(ALLOWED).size, ALLOWED.length, 'a place stands there twice')
})
