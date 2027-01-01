// Runs Orca's own unit tests inside the container, with our changes, and tries each red file again without them.
// node app-tests/unit.mjs [--shard=1/6] [--only=base|ours] [test files]
// With CHANGED, a list of changed files of this repository, only the tests that they reach run.
import { execFileSync, spawnSync } from 'node:child_process'
import { closeSync, existsSync, mkdtempSync, openSync, readFileSync, writeFileSync } from 'node:fs'
import { changedInRelease, near } from './reach.mjs'
import { red, read, verdict } from './verdict.mjs'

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
const wanted = JSON.parse(readFileSync(new URL('wanted.json', import.meta.url), 'utf8'))
const cache = mkdtempSync('/tmp/transforms-')

const git = (...rest) => execFileSync('git', ['-C', TREE, ...rest], { encoding: 'utf8', maxBuffer: 1 << 26 })
function ours() {
  process.stdout.write(execFileSync('node', ['/app/fork/apply.mjs', TREE], { encoding: 'utf8' }))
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
  const log = openSync(`${OUT}/${label}.log`, 'w')
  const split = shard && !files.length ? [`--shard=${shard}`] : []
  const { status, signal } = spawnSync('node', [
    'config/scripts/test-runtime/execution-policy/run-vitest.mjs', 'run', '--config', 'config/vitest.config.ts',
    '--reporter=default', '--reporter=json', `--outputFile.json=${result}`, `--maxWorkers=${process.env.WORKERS ?? 2}`, ...split, ...files
  ], {
    cwd: TREE, stdio: ['ignore', log, log],
    env: { ...process.env, ORCA_BALANCE_UNIT_SHARDS: '1', ORCA_SHARD_MANIFEST: manifest, ORCA_UNIT_MODULE_CACHE_PATH: cache }
  })
  closeSync(log)
  if (!existsSync(result)) throw new Error(`${label}: no result, exit ${status ?? signal}, see ${label}.log`)
  const found = read(JSON.parse(readFileSync(result, 'utf8')), TREE)
  const expected = split.length ? JSON.parse(readFileSync(manifest, 'utf8')).shards[part - 1].files : files
  const lost = expected.filter((file) => ![...found.keys()].some((one) => one === file || (!split.length && one.includes(file))))
  const tests = [...found.values()].reduce((sum, one) => sum + one.size, 0)
  console.log(`${label}: ${found.size} files, ${tests} tests, ${red(found).length} red, ${Math.round((Date.now() - started) / 1000)} s, exit ${status ?? signal}`)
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
  if (only !== 'base') ours()
  let picked = chosen
  const changed = process.env.CHANGED === undefined ? null : changedInRelease('/app', process.env.CHANGED.split('\n').filter(Boolean))
  if (changed) {
    // Our own files are not in the list of the release, but tests can import what imports them.
    const all = git('ls-files', '--cached', '--others', '--exclude-standard').split('\n').filter((file) => /^(src|config|tests)\//.test(file))
    picked = near(TREE, all, changed, STEPS).filter((file) => !/^(src\/packages\/xterm|tests\/e2e\/cross-version-wire)\//.test(file))
    console.log(`${changed.length} changed files reach ${picked.length} test files`)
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
    found = verdict({ ours: first, base, again, wanted })
  }
  for (const [kind, title] of Object.entries(TITLES)) {
    if (!found[kind]?.length) continue
    console.log(`\n${only ? `red in the run ${only}` : title}: ${found[kind].length}`)
    for (const { file, test, message, reason } of found[kind]) console.log(`  ${file} > ${test}\n      ${reason ?? message ?? ''}`)
  }
  writeFileSync(`${OUT}/verdict.json`, `${JSON.stringify({ shard, only, ...found }, null, 1)}\n`)
  if (!only && found.counts.length + found.old.length) process.exitCode = 1
}

try {
  main()
} catch (error) {
  console.log(`BROKEN ${error.message}`)
  process.exitCode = 3
}
