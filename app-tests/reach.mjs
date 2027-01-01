// Finds the tests of the release that a change of ours reaches.
// node app-tests/reach.mjs <commit> prints for the job at GitHub which parts run: all in six parts, the reached ones in one, or none.
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { join, posix } from 'node:path'
import { fileURLToPath } from 'node:url'

/** No unit test of the release reads these. */
const UNSEEN = /^(fork\/(linux|mac|phone|icon|test)\/|fork\/(names\.mjs|names\.sh|words\.json|pictures\.mjs|steps\.sh)$|docs\/|app-tests\/[\w-]+\.(test\.mjs|md)$|\.github\/)/

/** The files of the release that change with these files of ours, or null when that is not clear. */
export function changedInRelease(root, paths) {
  const files = new Set()
  for (const path of paths) {
    if (UNSEEN.test(path)) continue
    const here = existsSync(join(root, path))
    if (path === 'fork/calls.json') files.add('src/shared/ikarus/calls.ts')
    else if (path === 'app-tests/wanted.json') for (const { file } of JSON.parse(readFileSync(join(root, path), 'utf8'))) files.add(file)
    else if (here && /^fork\/seam\/.*\.json$/.test(path)) files.add(JSON.parse(readFileSync(join(root, path), 'utf8')).file)
    else if (here && path.startsWith('fork/own/')) files.add(path.slice('fork/own/'.length))
    else return null
  }
  return [...files].sort()
}

const ENDS = ['', '.ts', '.tsx', '.mts', '.cts', '.mjs', '.cjs', '.js', '/index.ts', '/index.tsx']
const PLACES = [['#shared/', 'src/shared/'], ['@renderer/', 'src/renderer/src/'], ['@/', 'src/renderer/src/']]
const IMPORT = /(?:from\s*|import\s*\(?\s*|require\(\s*|[mM]ock\(\s*|importActual(?:<[^>]*>)?\(\s*)['"]([^'"?]+)/g

/** The test files that import one of these files, or import a file that does, over at most so many steps. */
export function near(tree, files, changed, steps) {
  const all = new Set(files)
  const users = new Map()
  for (const file of files) {
    if (!/\.[mc]?[jt]sx?$/.test(file)) continue
    for (const [, name] of readFileSync(join(tree, file), 'utf8').matchAll(IMPORT)) {
      const place = PLACES.find(([start]) => name.startsWith(start))
      if (!place && !name.startsWith('.')) continue
      const path = posix.normalize(place ? place[1] + name.slice(place[0].length) : posix.join(posix.dirname(file), name))
      const found = [path, path.replace(/\.[mc]?js$/, '')].flatMap((one) => ENDS.map((end) => one + end)).find((one) => all.has(one))
      if (found) users.set(found, [...(users.get(found) ?? []), file])
    }
  }
  const seen = new Set(changed)
  let edge = [...changed]
  for (let step = 0; step < steps; step++) {
    edge = [...new Set(edge.flatMap((file) => users.get(file) ?? []))].filter((file) => !seen.has(file))
    for (const file of edge) seen.add(file)
  }
  return [...seen].filter((file) => all.has(file) && /\.test\.[mc]?[jt]sx?$/.test(file)).sort()
}

export function parts(changed, since) {
  if (!changed) return [1, 2, 3, 4, 5, 6].map((part) => `--shard=${part}/6`)
  return changed.length ? [`--since=${since}`] : []
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = fileURLToPath(new URL('..', import.meta.url))
  const since = process.argv[2]
  const paths = since ? execFileSync(join(root, 'app-tests/changed.sh'), [since], { encoding: 'utf8' }).split('\n').filter(Boolean) : null
  console.log(`parts=${JSON.stringify(parts(paths && changedInRelease(root, paths), since))}`)
}
