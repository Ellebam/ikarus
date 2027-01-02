// Finds the tests of the release that a change of ours reaches.
// node app-tests/reach.mjs <commit> prints for the job at GitHub which parts run: all in six parts, the reached ones in one, or none.
import { execFileSync } from 'node:child_process'
import { appendFileSync, existsSync, readFileSync } from 'node:fs'
import { join, posix } from 'node:path'
import { fileURLToPath } from 'node:url'

/** No unit test of the release reads these. */
const UNSEEN = /^(fork\/(linux|mac|pages|phone|icon|test)\/|fork\/(words\.json|pictures\.mjs|(handover|release|source)\.(mjs|json)|WORKER\.md|names\.mjs|(common|fetch|names|scope|steps)\.sh)$|docs\/|app-tests\/[\w-]+\.(test\.mjs|md)$|\.github\/)/

/** The files of the release that change with these files of ours, or null when that is not clear. */
export function changedInRelease(root, paths) {
  const files = new Set()
  const json = (path) => existsSync(join(root, path)) ? JSON.parse(readFileSync(join(root, path), 'utf8')) : null
  for (const path of paths) {
    if (UNSEEN.test(path) || path === 'app-tests/wanted.json') continue
    if (path === 'fork/calls.json') files.add('src/shared/ikarus/calls.ts')
    else if (/^fork\/seam\/.*\.json$/.test(path) && json(path)) files.add(json(path).file)
    else if (path.startsWith('fork/own/') && existsSync(join(root, path))) files.add(path.slice('fork/own/'.length))
    else return null
  }
  // Some tests start a program and import nothing of it. The list knows which file turned them red before.
  const changed = new Set(files)
  for (const { changes, tests } of json('app-tests/wanted.json')) {
    if (paths.includes('app-tests/wanted.json') || changes.some((path) => changed.has(json(path)?.file))) for (const file of Object.keys(tests)) files.add(file)
  }
  return [...files].sort()
}

const ENDS = ['', '.ts', '.tsx', '.mts', '.cts', '.mjs', '.cjs', '.js', '/index.ts', '/index.tsx']
const PLACES = [['#shared/', 'src/shared/'], ['@renderer/', 'src/renderer/src/'], ['@/', 'src/renderer/src/']]
const IMPORT = /(?:from\s*|import\s*\(?\s*|require\(\s*|[mM]ock\(\s*|importActual(?:<[^>]*>)?\(\s*)['"]([^'"?]+)/g

/** Who imports whom: file -> the files that import it. A file that nobody imports stands there too. */
export function imports(tree, files) {
  const all = new Set(files)
  const users = new Map(files.map((file) => [file, []]))
  for (const file of files) {
    if (!/\.[mc]?[jt]sx?$/.test(file)) continue
    for (const [, name] of readFileSync(join(tree, file), 'utf8').matchAll(IMPORT)) {
      const place = PLACES.find(([start]) => name.startsWith(start))
      if (!place && !name.startsWith('.')) continue
      const path = posix.normalize(place ? place[1] + name.slice(place[0].length) : posix.join(posix.dirname(file), name))
      const found = [path, path.replace(/\.[mc]?js$/, '')].flatMap((one) => ENDS.map((end) => one + end)).find((one) => all.has(one))
      if (found) users.get(found).push(file)
    }
  }
  return users
}

/** The test files that import one of these files, or import a file that does, over at most so many steps. */
export function near(users, changed, steps) {
  const seen = new Set(changed)
  let edge = [...changed]
  for (let step = 0; step < steps && edge.length; step++) {
    edge = [...new Set(edge.flatMap((file) => users.get(file) ?? []))].filter((file) => !seen.has(file))
    for (const file of edge) seen.add(file)
  }
  return [...seen].filter((file) => users.has(file) && /\.test\.[mc]?[jt]sx?$/.test(file)).sort()
}

const GUARD = 'src/shared/ikarus/stop-at-foreign-folders.ts'
/** The word of Orca for a test file that gets a process of its own. */
export const ALONE = '\n// @orca-isolated-worker\n'
/** The test files that switch our guard on. Orca runs many files in one process, and there the next one could not write into the folders of Orca. */
export function alone(users) {
  if (!users.has(GUARD)) throw new Error(`${GUARD} is gone, so nobody knows which tests switch our guard on`)
  return near(users, [GUARD], Infinity)
}

/** The tests of the whole list when a file of our own changed. A file of the release that the list knows may use it. */
export const triedToo = (wanted, changed) => changed.some((file) => /^src\/.*\/ikarus\//.test(file)) ? [...new Set(wanted.flatMap(({ tests }) => Object.keys(tests)))] : []

/** Our changed files that reach no test. Green says nothing about them, so the job names them. */
export function untested(root, paths, reached) {
  return paths.filter((path) => path.startsWith('fork/') && !reached(changedInRelease(root, [path]) ?? []).length)
}
export const warning = (paths) => paths.length
  ? `No unit test of the release reaches these changed files, so green says nothing about them:\n${paths.map((path) => `- ${path}`).join('\n')}\n` : ''

export function parts(changed, since) {
  if (!changed) return [1, 2, 3, 4, 5, 6].map((part) => `--shard=${part}/6`)
  return changed.length ? [`--since=${since}`] : []
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = fileURLToPath(new URL('..', import.meta.url))
  const since = process.argv[2]
  const paths = since ? execFileSync(join(root, 'app-tests/changed.sh'), [since], { encoding: 'utf8' }).split('\n').filter(Boolean) : null
  const changed = paths && changedInRelease(root, paths)
  console.log(`parts=${JSON.stringify(parts(changed, since))}`)
  // With tests to run, the container writes this with what it knows about the release.
  if (changed && !changed.length && process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `No test ran.\n\n${warning(untested(root, paths, (files) => files))}`)
}
