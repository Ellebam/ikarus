// Runs Orca's own unit tests inside the container, with our changes, and tries each red file again without them.
// node app-tests/unit.mjs [--shard=1/6] [--only=base|ours] [test files]
// With CHANGED, a list of changed files of this repository, only the tests that they reach run.
import { execFileSync, spawnSync } from 'node:child_process'
import { appendFileSync, closeSync, cpSync, existsSync, mkdtempSync, openSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { rename } from './names.mjs'
import { ALONE, alone, changedInRelease, imports, near, triedToo, untested, warning } from './reach.mjs'
import { belongs, entries, faults, proven, red, read, verdict } from './verdict.mjs'

const TREE = '/work/orca'
/** How many imports a test may be away from a changed file. */
const STEPS = 4
const OUT = '/out'
const args = process.argv.slice(2)
const option = (name) => args.find((arg) => arg.startsWith(`--${name}=`))?.split('=')[1]
const shard = option('shard')
const only = option('only')
const chosen = args.filter((arg) => !arg.startsWith('-'))
// An option with a typing mistake would start all tests.
const [part, parts] = /^--shard=([1-9]\d*)\/([1-9]\d*)$/.exec(args.find((arg) => arg.startsWith('--shard')) ?? '--shard=1/1')?.slice(1).map(Number) ?? []
const unknown = args.filter((arg) => arg.startsWith('-') && !/^--(shard=\d+\/\d+|only=(base|ours))$/.test(arg))
if (unknown.length || !(part <= parts)) {
  console.log(`BROKEN cannot use ${unknown.join(' ') || `part ${shard}`}`)
  process.exit(2)
}
const list = (name) => JSON.parse(readFileSync(new URL(name, import.meta.url), 'utf8'))
const cache = mkdtempSync('/tmp/transforms-')

/** For the log, and for the page of the job at GitHub. */
function say(text) {
  console.log(text)
  appendFileSync(`${OUT}/summary.md`, `${text}\n`)
}
let users
/** Who imports whom, read once. Our own files are not in the list of the release, but tests can import what imports them. */
const graph = () => users ??= imports(TREE, git('ls-files', '--cached', '--others', '--exclude-standard').split('\n').filter((file) => /^(src|config|tests)\//.test(file)))
let guarded
const git = (...rest) => execFileSync('git', ['-C', TREE, ...rest], { encoding: 'utf8', maxBuffer: 1 << 26 })
function ours(without = []) {
  const names = list('names.json')
  const copy = mkdtempSync('/tmp/ours-')
  cpSync('/app/fork', `${copy}/fork`, { recursive: true })
  for (const change of without) rmSync(`${copy}/${change}`)
  process.stdout.write(execFileSync('node', [`${copy}/fork/apply.mjs`, TREE], { encoding: 'utf8' }))
  // A real build writes here what it was made of (fork/source.mjs). The container has no history, so our commit is an invented one.
  const lock = readFileSync('/app/orca.lock', 'utf8')
  const [release, releaseCommit, tree] = ['release', 'commit', 'tree'].map((key) => new RegExp(`^${key} = "(.*)"$`, 'm').exec(lock)[1])
  writeFileSync(`${TREE}/src/shared/ikarus/source.json`, JSON.stringify({ release, releaseCommit, tree, commit: '0'.repeat(40), changes: '0'.repeat(40), open: [] }))
  const tests = git('grep', '-lF', ...names.flatMap(({ from }) => ['-e', from]), '--', 'src/*.test.ts', 'src/*/testing/*.ts').trim().split('\n')
  const changed = rename(names, Object.fromEntries(tests.map((file) => [file, readFileSync(`${TREE}/${file}`, 'utf8')])))
  for (const [file, text] of Object.entries(changed)) writeFileSync(`${TREE}/${file}`, text)
  for (const { from, to, places, files } of names) console.log(`${from} is ${to} now in ${places} places of ${files} test files`)
  guarded ??= alone(graph())
  for (const file of guarded) appendFileSync(`${TREE}/${file}`, ALONE)
  console.log(`a process of its own, because it switches our guard on: ${guarded.join(', ')}`)
}
function untouched() {
  git('reset', '-q', '--hard')
  git('clean', '-fdq')
  const left = git('status', '--porcelain')
  if (left) throw new Error(`the release is not untouched:\n${left}`)
}

/** One run of Vitest. A run that wrote no result, lost a file or ended red without a red test throws, so it is never green. */
function run(label, files) {
  const started = Date.now()
  const result = `${OUT}/${label}.json`
  const manifest = `${OUT}/${label}-files.json`
  const outside = `${OUT}/${label}-outside.json`
  const log = openSync(`${OUT}/${label}.log`, 'w')
  const split = shard && !files.length ? [`--shard=${shard}`] : []
  const { status, signal } = spawnSync('node', [
    'config/scripts/test-runtime/execution-policy/run-vitest.mjs', 'run', '--config', 'config/vitest.config.ts',
    '--reporter=default', '--reporter=json', '--reporter=/app/app-tests/outside.mjs', `--outputFile.json=${result}`, `--maxWorkers=${process.env.WORKERS ?? 2}`, ...split, ...files
  ], {
    cwd: TREE, stdio: ['ignore', log, log],
    env: { ...process.env, OUTSIDE: outside, ORCA_BALANCE_UNIT_SHARDS: '1', ORCA_SHARD_MANIFEST: manifest, ORCA_UNIT_MODULE_CACHE_PATH: cache }
  })
  closeSync(log)
  if (!existsSync(result) || !existsSync(outside)) throw new Error(`${label}: no result, exit ${status ?? signal}, see ${label}.log`)
  const errors = JSON.parse(readFileSync(outside, 'utf8'))
  const nowhere = errors.find(({ file }) => !file)
  if (nowhere) throw new Error(`${label}: an error belongs to no test file: ${nowhere.message}`)
  const found = read(JSON.parse(readFileSync(result, 'utf8')), TREE, errors)
  const expected = split.length ? JSON.parse(readFileSync(manifest, 'utf8')).shards[part - 1].files : files
  const lost = expected.filter((file) => ![...found.keys()].some((one) => one === file || (!split.length && one.includes(file))))
  const tests = [...found.values()].reduce((sum, one) => sum + one.size, 0)
  say(`${label}: ${found.size} files, ${tests} tests, ${red(found).length} red, ${Math.round((Date.now() - started) / 1000)} s, exit ${status ?? signal}`)
  if (lost.length || tests === 0) throw new Error(`${label}: ${lost.length} files gave no result: ${lost.slice(0, 5).join(', ')}`)
  if (status !== 0 && red(found).length === 0) throw new Error(`${label}: ended with ${status ?? signal} and no red test, see ${label}.log`)
  return found
}

const TITLES = {
  counts: 'RED with our changes and green without them',
  old: 'RED entries of wanted.json that are green again, take them off',
  wanted: 'changed on purpose, see wanted.json',
  chance: 'red once and green at the second try, both with our changes',
  without: 'red without our changes too'
}
function main() {
  const entry = list('wanted.json')
  const wrong = faults(entry, '/app', TREE)
  if (wrong.length) throw new Error(`app-tests/wanted.json: ${wrong.join(', ')}`)
  if (only !== 'base') ours()
  let picked = chosen
  const paths = process.env.CHANGED?.split('\n').filter(Boolean)
  const changed = paths ? changedInRelease('/app', paths) : null
  if (changed) {
    const reached = (files) => near(graph(), files, STEPS).filter((file) => !/^(src\/packages\/xterm|tests\/e2e\/cross-version-wire)\//.test(file))
    const found = reached(changed)
    picked = [...new Set([...found, ...triedToo(entry, changed)])]
    say(`${changed.length} changed files reach ${found.length} test files over at most ${STEPS} imports, and ${picked.length - found.length} more of wanted.json run too.\n\n${warning(untested('/app', paths, reached))}`)
    if (!picked.length) return
  }
  const first = run(only ?? 'ours', picked)
  const files = [...new Set(red(first).map(({ file }) => file))]
  let found = { counts: red(first), old: [] }
  if (!only) {
    untouched()
    const base = files.length ? run('base', files) : new Map()
    ours()
    const again = files.length ? run('again', files) : new Map()
    found = verdict({ ours: first, base, again, wanted: entries(entry) })
    const sets = Object.entries(Object.groupBy(found.wanted, ({ changes }) => changes.join(' ')))
    found.wanted = []
    for (const [index, [, some]] of sets.entries()) {
      untouched()
      ours(some[0].changes)
      const one = proven(some, run(`wanted-${index + 1}`, [...new Set(some.map(({ file }) => file))]))
      found.wanted.push(...one.wanted)
      found.counts.push(...one.counts)
      const { changes } = some[0]
      for (const change of changes.length > 1 ? changes : []) {
        untouched()
        ours(changes.filter((other) => other !== change))
        const name = `wanted-${index + 1}-${changes.indexOf(change) + 1}`
        found.counts.push(...belongs(one.wanted, change, run(name, [...new Set(one.wanted.map(({ file }) => file))])))
      }
    }
  }
  for (const [kind, title] of Object.entries(TITLES)) {
    if (!found[kind]?.length) continue
    say(`\n${only ? `red in the run ${only}` : title}: ${found[kind].length}`)
    for (const { file, test, message, reason } of found[kind]) say(`- ${file} > ${test}\n  ${(kind === 'counts' ? message : reason ?? message) ?? ''}`)
  }
  writeFileSync(`${OUT}/verdict.json`, `${JSON.stringify({ shard, only, ...found }, null, 1)}\n`)
  if (found.counts.length + found.old.length) process.exitCode = 1
}

try {
  main()
} catch (error) {
  say(`BROKEN ${error.message}`)
  process.exitCode = 3
}
