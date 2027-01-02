// Says for each release of Orca whether our changes fit, were repaired by the one fixed rule, or stop:
//   node fork/fit.mjs <repository with the releases> <release that the list fits> <release...> [--write]
// Nothing of a release runs. The verdict comes from apply.mjs itself, on a copy of the files that our list names.
// The fixed rule: a file is gone and exactly one other file holds all its changes and at least half of its lines. Then the
// file has moved, and --write puts the new path into fork/seam. Everything else stops, and a person decides.
import { execFileSync, spawnSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, posix } from 'node:path'
import { fileURLToPath } from 'node:url'

const fork = dirname(fileURLToPath(import.meta.url))
const LIMIT = 2 ** 30
const brand = JSON.parse(readFileSync(join(fork, 'brand.json'), 'utf8'))
/** The words of a change, as apply.mjs fills them in. The test holds both together. */
const WORDS = {
  name: brand.name,
  id: brand.id,
  link: brand.linkWord,
  data: brand.innerName,
  port: String(brand.port),
  user: brand.folders.user.replace('~/', ''),
  home: brand.folders.workspaces.split('/')[1]
}
/** No place for a change: tests, samples and files that a program makes. */
const NOT_OURS = /\.(test|spec|generated)\.|(^|\/)(__tests__|__fixtures__|fixtures|generated)\//

const isOurs = (path) => path.toLowerCase().split('/').includes('ikarus')
/** Git keeps such a path, but on a disk it leads out of the folder of the release, or it changes what a person reads. */
const isOutside = (path) => /[\\\p{Cc}]/u.test(path) || path.split('/').some((part) => ['', '.', '..', '.git'].includes(part.toLowerCase()))

/** Git without the settings of this computer and without variables that point to another repository. */
function git(repository, args, input) {
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('GIT_')))
  Object.assign(env, { GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1', GIT_NO_LAZY_FETCH: '1', GIT_TERMINAL_PROMPT: '0', GIT_CEILING_DIRECTORIES: dirname(realpathSync(repository)) })
  return execFileSync('git', ['--literal-pathspecs', ...args], { cwd: repository, env, input, maxBuffer: LIMIT, stdio: ['pipe', 'pipe', 'pipe'] })
}

/** The plain files of a release with their content on demand. A link or a part of another repository is no file here. */
function open(repository, name) {
  let commit
  try {
    commit = git(repository, ['rev-parse', '-q', '--verify', '--end-of-options', `${name}^{commit}`]).toString().trim()
  } catch {
    throw new Error(`no release ${name} in ${repository}`)
  }
  const blobs = new Map()
  for (const row of git(repository, ['ls-tree', '-rz', commit]).toString().split('\0')) {
    const [, mode, blob, path] = row.match(/^(\d+) \w+ (\w+)\t([^]*)$/) ?? []
    if (mode === '100644' || mode === '100755') blobs.set(path, blob)
  }
  const known = new Map()
  const load = (paths) => {
    const wanted = paths.filter((path) => blobs.has(path) && !known.has(path))
    if (!wanted.length) return
    const out = git(repository, ['cat-file', '--batch'], `${wanted.map((path) => blobs.get(path)).join('\n')}\n`)
    let at = 0
    for (const path of wanted) {
      const end = out.indexOf(10, at)
      const size = Number(out.subarray(at, end).toString().split(' ')[2])
      known.set(path, out.subarray(end + 1, end + 1 + size).toString())
      at = end + 1 + size + 1
    }
  }
  return {
    name,
    paths: [...blobs.keys()],
    has: (path) => blobs.has(path),
    load,
    read: (path) => (load([path]), known.get(path)),
    /** The files that hold one of these texts in a line. One search for all, because it reads the whole release. */
    holding(texts) {
      try {
        const out = git(repository, ['grep', '-lzIF', '--no-color', '--full-name', ...texts.flatMap((text) => ['-e', text]), commit]).toString()
        return out.split('\0').filter(Boolean).map((row) => row.slice(commit.length + 1))
      } catch (error) {
        if (error.status === 1) return []
        throw error
      }
    }
  }
}

function seamsOf(folder, below = '') {
  return readdirSync(join(folder, below), { withFileTypes: true }).flatMap((entry) => {
    const path = posix.join(below, entry.name)
    if (entry.isDirectory()) return seamsOf(folder, path)
    return path.endsWith('.json') ? [{ name: path.slice(0, -'.json'.length), ...JSON.parse(readFileSync(join(folder, path), 'utf8')) }] : []
  })
}

/** Runs apply.mjs with this list on the files it names, and gives its complaint for each change that did not go in. */
function apply(release, seams) {
  const work = mkdtempSync(join(tmpdir(), 'ikarus-fit-'))
  try {
    for (const name of ['apply.mjs', 'brand.json', 'calls.json']) cpSync(join(fork, name), join(work, 'fork', name))
    const put = (path, text) => {
      mkdirSync(dirname(join(work, path)), { recursive: true })
      writeFileSync(join(work, path), text)
    }
    mkdirSync(join(work, 'tree'))
    mkdirSync(join(work, 'fork/seam'))
    for (const { name, ...seam } of seams) put(`fork/seam/${name}.json`, JSON.stringify(seam))
    const files = [...new Set(seams.map((seam) => seam.file))].filter(release.has)
    release.load(files)
    for (const file of files) put(join('tree', file), release.read(file))
    const result = spawnSync(process.execPath, [join(work, 'fork/apply.mjs'), join(work, 'tree')], { encoding: 'utf8' })
    if (result.status === 0) return new Map()
    const failed = new Map()
    for (const line of result.stderr.split('\n')) {
      const seam = seams.find(({ name }) => line.startsWith(`${name}: `))
      if (seam) failed.set(seam.name, line.slice(seam.name.length + 2))
    }
    if (!failed.size) throw new Error(`apply.mjs gave no verdict: ${result.stderr.trim().split('\n')[0]}`)
    return failed
  } finally {
    rmSync(work, { recursive: true })
  }
}

const linesOf = (text) => new Set(text.split('\n').map((line) => line.trim()).filter(Boolean))

/** For each file that is gone the one file that it has become. A file without a sure one is left out. */
function follow(before, release, seams) {
  const gone = [...new Set(seams.map((seam) => seam.file))].filter((file) => before.has(file) && !release.has(file))
  if (!gone.length) return new Map()
  const wanted = new Map(gone.map((file) => [file, seams.filter((seam) => seam.file === file).map((seam) => seam.line.trim())]))
  const longest = [...wanted.values()].map((lines) => lines.reduce((a, b) => (b.length > a.length ? b : a)))
  const candidates = release.holding([...new Set(longest)]).filter((path) => !NOT_OURS.test(path) && !before.has(path))
  release.load(candidates)
  before.load(gone)
  const now = new Map(candidates.map((path) => [path, linesOf(release.read(path))]))
  const found = new Map()
  for (const file of gone) {
    const old = linesOf(before.read(file))
    const same = candidates.filter((path) => {
      const lines = now.get(path)
      return wanted.get(file).every((line) => lines.has(line)) && [...old].filter((line) => lines.has(line)).length * 2 >= old.size
    })
    if (same.length === 1) found.set(file, same[0])
  }
  return found
}

/** The change at its new file. A path to a folder of ours is counted again, any other relative path of ours is not sure. */
function move(seam, to) {
  let sure = true
  const change = (line) =>
    line.replace(/(['"])(\.\.?\/[^'"]+)\1/g, (all, quote, path) => {
      if (posix.dirname(seam.file) === posix.dirname(to) || seam.line.includes(all)) return all
      const target = posix.join(posix.dirname(seam.file), path)
      if (!isOurs(target)) sure = false
      const fresh = posix.relative(posix.dirname(to), target)
      return `${quote}${fresh.startsWith('.') ? fresh : `./${fresh}`}${quote}`
    })
  const text = Array.isArray(seam.text) ? seam.text.map(change) : change(seam.text)
  return sure ? { ...seam, file: to, text } : undefined
}

const count = (number, noun) => `${number} ${noun}${number === 1 ? '' : 's'}`

const KINDS = {
  none: 'no place',
  more: 'more than one place',
  fewer: 'fewer places than before',
  taken: 'our text there already',
  other: 'a fault in its own file'
}

/** Why this change does not go in. apply.mjs also takes a tree that we changed before, so it lets our own text pass. A
 * release is clean, there each change must find its own line, and our text in it came from somebody else. */
function problem(release, { file, line, text, hit = [1, 1] }, complaint) {
  const lines = (release.read(file) ?? '').split('\n').map((one) => one.trim())
  const times = lines.filter((one) => one === line.trim()).length
  const total = hit[1]
  const ours = [text].flat().map((one) => one.replace(/%([a-z]+)%/g, (all, word) => WORDS[word] ?? all).trim())
  const taken = lines.some((_, at) => ours.every((one, n) => lines[at + n] === one))
  if (times > total) return { kind: 'more', row: `${times} places` }
  if (times < total && !complaint) return { kind: 'taken', row: 'our text stands there already, our line does not' }
  if (times === 0) return { kind: 'none', row: 'no place' }
  if (times < total) return { kind: 'fewer', row: `${count(times, 'place')}, expected ${total}` }
  if (taken) return { kind: 'taken', row: 'our text stands there already' }
  return complaint ? { kind: 'other', row: complaint } : {}
}

/** One sentence about one release, one row for each change that needs a look, and the list as it fits there. */
function fit(before, release, seams) {
  const outside = release.paths.find(isOutside)
  if (outside) return { word: 'stops', why: 'the release has a path that leaves its folder', rows: [JSON.stringify(outside)] }
  const theirs = release.paths.find(isOurs)
  if (theirs) return { word: 'stops', why: 'the release has a file in a folder of ours', rows: [theirs] }
  let list = seams
  let failed = apply(release, list)
  const moves = []
  for (const [file, to] of failed.size ? follow(before, release, seams) : []) {
    const all = seams.filter((seam) => seam.file === file)
    const fresh = all.map((seam) => move(seam, to))
    if (fresh.includes(undefined)) continue
    list = list.map((seam) => fresh[all.indexOf(seam)] ?? seam)
    moves.push(`${file} is now ${to} (${all.map((seam) => seam.name).sort().join(', ')})`)
  }
  if (moves.length) failed = apply(release, list)
  const problems = list.map((seam) => ({ ...seam, ...problem(release, seam, failed.get(seam.name)) })).filter(({ kind }) => kind)
  if (!problems.length) {
    if (moves.length) return { word: 'repaired', why: `${count(moves.length, 'file')} moved with all changes of ours`, rows: moves, list }
    return { word: 'fits', why: `${count(list.length, 'change')} in ${count(new Set(list.map((seam) => seam.file)).size, 'file')}`, rows: [], list }
  }
  const why = Object.keys(KINDS)
    .map((kind) => [problems.filter((one) => one.kind === kind).length, KINDS[kind]])
    .filter(([number]) => number)
    .map(([number, text]) => `${count(number, 'change')} with ${text}`)
  const rows = problems.map(({ name, file, row }) => `${name} (${file}): ${row}`)
  return { word: 'stops', why: why.join(' and '), rows: rows.sort() }
}

const releases = (repository) => {
  if (!existsSync(repository)) throw new Error(`no repository ${repository}`)
  return (name) => open(repository, name)
}

function main() {
  const words = process.argv.slice(2)
  const options = words.filter((word) => word.startsWith('-'))
  const [repository, base, ...names] = words.filter((word) => !word.startsWith('-'))
  const wrong = options.find((option) => option !== '--write')
  if (wrong) throw new Error(`unknown option ${wrong}`)
  if (!names.length || (options.length && names.length > 1)) {
    throw new Error('usage: node fork/fit.mjs <repository> <release that the list fits> <release...>, and --write only with one release')
  }
  const release = releases(repository)
  const before = release(base)
  const seams = seamsOf(join(fork, 'seam'))
  if (seams.some((seam) => problem(before, seam).kind)) throw new Error(`the list does not fit ${base}, so nobody can say where a file went`)
  for (const tree of names.map(release)) {
    const result = fit(before, tree, seams)
    const fresh = result.word === 'repaired' && options.length ? result.list.filter((seam) => !seams.includes(seam)) : []
    for (const { name, ...seam } of fresh) writeFileSync(join(fork, 'seam', `${name}.json`), `${JSON.stringify(seam, null, 2)}\n`)
    const why = fresh.length ? `${result.why}, ${count(fresh.length, 'file')} in fork/seam written` : result.why
    console.log([`${tree.name} ${result.word}: ${why}`, ...result.rows].join('\n  '))
    if (result.word === 'stops') process.exitCode = 1
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) {
  try {
    main()
  } catch (error) {
    console.error(error.message)
    process.exitCode = 2
  }
}
