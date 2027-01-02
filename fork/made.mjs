// Puts our changes into a release and then makes the files again that programs of the release make.
// It runs code of the release, so use it only in a closed container and only after the release was read.
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { closeSync, existsSync, lstatSync, mkdirSync, mkdtempSync, openSync, readdirSync, readFileSync, readlinkSync, realpathSync, rmdirSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { delimiter, dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const HERE = dirname(fileURLToPath(import.meta.url))
/** Orca names each program that writes files like this in its package.json, so a new one is found by itself. */
const MAKER = /^(generate|sync):/

class Stop extends Error {}

/** Text of the release can hold signs that move the screen or hide something. */
const plain = (text) => text.replace(/\p{C}/gu, '?')
const list = (names) => names.slice(0, 20).map(plain).join(', ') + (names.length > 20 ? ` and ${names.length - 20} more` : '')

/** Git runs no program of the release, such as a hook. */
function git(tree, args, input) {
  const quiet = ['-c', 'core.hooksPath=/dev/null', '-c', 'core.fsmonitor=false', '--literal-pathspecs']
  const { status, stdout, stderr } = spawnSync('git', ['-C', tree, ...quiet, ...args], { encoding: 'utf8', input, maxBuffer: 1 << 28 })
  if (status !== 0) throw new Stop(`Git fails in the release: ${plain((stderr ?? 'it does not start').split('\n')[0])}`)
  return stdout
}
const names = (tree, ...args) => git(tree, args).split('\0').filter(Boolean)

/** The checksum of each state of a file that was read once. */
const read = new Map()

/** Kind, right and checksum of a file. */
function mark(path) {
  const stat = lstatSync(path, { bigint: true })
  if (stat.isSymbolicLink()) return `link ${readlinkSync(path)}`
  if (!stat.isFile()) return 'no file'
  const state = [stat.dev, stat.ino, stat.size, stat.mtimeNs, stat.ctimeNs].join(' ')
  if (!read.has(state)) read.set(state, createHash('sha256').update(readFileSync(path)).digest('hex'))
  return `${stat.mode & 0o100n} ${read.get(state)}`
}

/** Each file in the folder with its mark. Git can be told not to see a change, so it is not asked. Dependencies are not looked at. */
function look(tree, folder = '', found = new Map()) {
  for (const entry of readdirSync(join(tree, folder), { withFileTypes: true })) {
    const name = join(folder, entry.name)
    if (entry.name === 'node_modules' || name === '.git') continue
    if (entry.isDirectory()) look(tree, name, found)
    else found.set(name, mark(join(tree, name)))
  }
  return found
}

/** Each file that differs, with its mark now. One that is gone has none. */
function differs(before, now) {
  const all = [...new Set([...before.keys(), ...now.keys()])]
  return new Map(all.filter((name) => before.get(name) !== now.get(name)).map((name) => [name, now.get(name) ?? '']))
}

/** Takes these files back to the start. A file can stand where a folder was, so all go before one comes back. */
function back(tree, start, changed) {
  for (const name of [...changed].sort()) {
    rmSync(join(tree, name), { recursive: true, force: true })
    try {
      for (let folder = dirname(name); folder !== '.'; folder = dirname(folder)) rmdirSync(join(tree, folder))
    } catch {
      // The folder holds something else, so it stays.
    }
  }
  const known = changed.filter((name) => start.known.has(name))
  if (known.length) git(tree, ['checkout', '-q', start.commit, '--pathspec-from-file=-', '--pathspec-file-nul'], known.join('\0'))
}

function scripts(tree) {
  try {
    return JSON.parse(readFileSync(join(tree, 'package.json'), 'utf8'))?.scripts ?? {}
  } catch (error) {
    throw new Stop(`package.json cannot be read: ${plain(error.message)}`)
  }
}

function makers(all) {
  const found = Object.keys(all).filter((name) => MAKER.test(name))
  if (!found.length) throw new Stop('package.json names no program that makes files')
  return found
}

/** Runs one program. Gives nothing when it works, and otherwise its name with the reason. */
function fails(tree, room, name, text, limit) {
  const own = Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.startsWith('XDG_')))
  const env = { ...own, HOME: join(room, 'home'), TMPDIR: join(room, 'tmp'), PATH: [join(tree, 'node_modules/.bin'), process.env.PATH].join(delimiter) }
  const out = join(room, 'out')
  const file = openSync(out, 'w')
  // A file takes the output, because a child that goes on would keep a pipe open.
  const run = spawnSync('sh', ['-c', text], { cwd: tree, env, stdio: ['ignore', file, file], detached: true, timeout: limit, killSignal: 'SIGKILL' })
  try {
    // A program that does not start has the number 0, and that would mean this process and its caller.
    if (run.pid > 0) process.kill(-run.pid, 'SIGKILL')
  } catch {
    // No child was left.
  }
  closeSync(file)
  const lines = readFileSync(out, 'utf8').split('\n').map((line) => line.trim()).filter(Boolean)
  if (run.status === 0) return undefined
  const code = run.error?.code
  const why = code ? (code === 'ETIMEDOUT' ? `not done after ${limit / 1000} seconds` : `it does not start: ${code}`) : (lines.find((line) => /error: |^error\b/i.test(line)) ?? lines[0] ?? 'it gives no reason')
  return `${plain(name)} (${plain(why).slice(0, 200)})`
}

/**
 * Runs all programs until nothing changes any more. Gives those that failed in the last round, with the reason.
 * The second round always runs, because a step can go through a place that is not looked at.
 * One that failed in the untouched release can fail here too, but must not leave a part of its work.
 */
function make(tree, room, all, which, when, limit, broken = new Map()) {
  // One program can read what another one made, so the longest chain in the worst order needs a round for each.
  const rounds = which.length + 1
  let before = look(tree)
  let moved = []
  for (let round = 0; round < rounds; round++) {
    // A program can ask Git which files there are.
    git(tree, ['add', '-A'])
    const failed = new Map()
    for (const name of which) {
      const was = broken.has(name) ? look(tree) : undefined
      const why = fails(tree, room, name, all[name], limit)
      if (why) failed.set(name, why)
      const half = why && was ? [...differs(was, look(tree)).keys()] : []
      if (half.length) throw new Stop(`fails with our changes: ${why} and leaves files half made: ${list(half)}`)
    }
    const after = look(tree)
    moved = [...differs(before, after).keys()]
    if (round && !moved.length) return failed
    before = after
  }
  throw new Stop(`${when} the programs of the release still change files after ${rounds} rounds: ${list(moved)}`)
}

/** One that needs the network cannot make its file here. Orca's own check must then say that the file is right. */
const content = (tree, room, all, name, limit) => {
  const check = all[name.replace(MAKER, 'verify:')]
  return check !== undefined && !fails(tree, room, name, check, limit)
}

/** Gives a run a home and a temporary folder of its own, so that no store of one run reaches the other. */
function apart(work) {
  const room = realpathSync(mkdtempSync(join(tmpdir(), 'made-')))
  try {
    for (const name of ['home', 'tmp']) mkdirSync(join(room, name))
    return work(room)
  } finally {
    rmSync(room, { recursive: true, force: true })
  }
}

/** Runs the programs in a copy of the untouched release and gives what they change and who fails there. */
function untouched(tree, room, start, limit) {
  const copy = join(room, 'release')
  const done = spawnSync('cp', ['-a', tree, copy], { stdio: ['ignore', 'ignore', 'pipe'], encoding: 'utf8' })
  if (done.status !== 0) throw new Stop(`the release cannot be copied: ${plain((done.stderr ?? 'cp does not start').split('\n')[0])}`)
  const all = scripts(copy)
  const broken = make(copy, room, all, makers(all), 'in the untouched release', limit)
  const lost = [...broken].filter(([name]) => !content(copy, room, all, name, limit)).map(([, why]) => why)
  if (lost.length) throw new Stop(`fails in the untouched release already: ${lost.join(', ')}`)
  const far = [...differs(start.files, look(tree)).keys()]
  if (far.length) throw new Stop(`programs of the release write outside their folder: ${list(far)}`)
  return { old: differs(start.files, look(copy)), broken }
}

export function made(given, apply = join(HERE, 'apply.mjs'), limit = 300_000) {
  const tree = realpathSync(given)
  // The .git of a subfolder or a linked worktree belongs to somebody else too.
  if (!lstatSync(join(tree, '.git'), { throwIfNoEntry: false })?.isDirectory()) throw new Stop('the release must be a Git checkout of its own')
  if (lstatSync(join(tree, 'node_modules'), { throwIfNoEntry: false })?.isSymbolicLink()) throw new Stop('node_modules is a link, install the dependencies in the folder itself')
  if (git(tree, ['status', '--porcelain'])) throw new Stop('the release has changes already, take an untouched one')
  const commit = spawnSync('git', ['-C', tree, 'rev-parse', '-q', '--verify', 'HEAD^{commit}'], { encoding: 'utf8' }).stdout.trim()
  if (!commit) throw new Stop('the checkout of the release has no commit')
  const rows = names(tree, 'ls-tree', '-rz', commit).map((row) => row.split(/\t(.*)/s))
  const inner = rows.filter(([kind]) => kind.startsWith('160000')).map(([, name]) => name)
  if (inner.length) throw new Stop(`the release holds another repository: ${list(inner)}`)
  const start = { commit, known: new Set(rows.map(([, name]) => name)), files: look(tree) }
  const { old, broken } = apart((room) => untouched(tree, room, start, limit))

  const put = spawnSync(process.execPath, [apply, tree], { stdio: ['ignore', 'ignore', 'inherit'] })
  if (put.status !== 0) throw new Stop('our changes do not fit this release, ask fork/fit.mjs where')
  const ours = differs(start.files, look(tree))
  // Our changes can add a program or change one.
  const all = scripts(tree)
  const run = makers(all)
  const checked = apart((room) => {
    const failed = make(tree, room, all, run, 'with our changes', limit, broken)
    const fine = [...failed.keys()].filter((name) => broken.has(name) && content(tree, room, all, name, limit))
    for (const name of fine) failed.delete(name)
    if (failed.size) throw new Stop(`fails with our changes: ${[...failed.values()].join(', ')}`)
    return fine
  })

  const now = look(tree)
  const taken = [...ours].filter(([name, was]) => (now.get(name) ?? '') !== was).map(([name]) => name)
  if (taken.length) throw new Stop(`programs of the release change files of ours: ${list(taken)}. Put the finished text into our change or change what the program reads`)
  // What we or a program staged or committed is taken back. The files stay.
  git(tree, ['reset', '-q', commit])
  // Git cannot bring back a file that it leaves out, so such a file stays as the programs leave it.
  const fresh = new Set(names(tree, 'ls-files', '-oz', '--exclude-standard'))
  const end = [...differs(start.files, now)].filter(([name]) => !ours.has(name) && (start.known.has(name) || fresh.has(name)))
  const made = end.filter(([name, is]) => old.get(name) !== is).map(([name]) => name)
  // Orca forgot to make the others again. Our changes have no part in that, so they stay as Orca ships them.
  // Where a file took the place of a folder, both belong together.
  const near = (name) => made.some((other) => other === name || other.startsWith(`${name}/`) || name.startsWith(`${other}/`))
  const [again, same] = [true, false].map((want) => end.map(([name]) => name).filter((name) => near(name) === want).sort())
  back(tree, start, same)
  // A rule for line ends or a link in the place of a folder can change what comes back, or reach another file.
  for (const name of same) start.files.has(name) ? now.set(name, start.files.get(name)) : now.delete(name)
  const wrong = [...differs(now, look(tree)).keys()]
  if (wrong.length) throw new Stop(`some files cannot be taken back to what Orca ships: ${list(wrong)}`)
  return { programs: run.length - checked.length, checked, old: same, again }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) {
  const [tree, ...rest] = process.argv.slice(2)
  if (!tree || rest.length || !existsSync(join(tree, 'package.json'))) {
    console.error('usage: node fork/made.mjs <folder of an untouched release with its dependencies>')
    process.exit(2)
  }
  try {
    const { programs, checked, old, again } = made(resolve(tree))
    console.log(`fits  ${programs} programs of the release made their files again, ${again.length} changed with our changes`)
    for (const name of checked) console.log(`  only checked, it cannot run here: ${plain(name)}`)
    for (const name of again) console.log(`  made again: ${plain(name)}`)
    for (const name of old) console.log(`  the same without our changes, left as Orca ships it: ${plain(name)}`)
  } catch (error) {
    console.log(`stops  ${error instanceof Stop ? error.message : plain(String(error.message).split('\n')[0])}`)
    process.exitCode = 1
  }
}
