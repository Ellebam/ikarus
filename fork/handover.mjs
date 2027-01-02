// What one job of the build hands to the next one.
//   node fork/handover.mjs give <name> <folder> <box>                         puts the files into the box and prints two checksums
//   node fork/handover.mjs take <name> <box> <folder> <files sum> <list sum>  checks the box and puts its files into the folder
// fork/handover.json says which files may leave a job, and apart from them which of these are programs. A file that no rule names stops both sides, and a box that is
// not the one of the checksums is not opened. The box is our own simple form, so no unpacking program reads foreign bytes.
import { createHash } from 'node:crypto'
import { closeSync, createReadStream, existsSync, lstatSync, mkdirSync, mkdtempSync, openSync, readdirSync, readFileSync, readlinkSync, readSync, renameSync, rmSync, statSync, symlinkSync, writeFileSync, writeSync } from 'node:fs'
import { dirname, join, posix, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const ALL = JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), 'handover.json'), 'utf8'))
const sum = (bytes) => createHash('sha256').update(bytes).digest('hex')

/** ** is any folders, * any part of a name, {a,b} one of these. */
const pattern = (text) => new RegExp(`^${text.replace(/\*\*\/|\*\*|\*|\{[^}]*\}|[.+?^$()|[\]\\]/g, (part) => {
  if (part === '**/') return '(?:[^/]+/)*'
  if (part === '**') return '.*'
  if (part === '*') return '[^/]*'
  if (part[0] === '{') return `(?:${part.slice(1, -1).split(',').map((one) => one.replace(/[.+]/g, '\\$&')).join('|')})`
  return `\\${part}`
})}$`)

const plain = (path) => typeof path === 'string' && !/[\\\x00-\x1f\x7f]/.test(path) && path.split('/').every((part) => !['', '.', '..'].includes(part))
const below = (folder, path) => path === folder || path.startsWith(`${folder}/`)

/** The first bytes of a program for a Mac, for Linux or for Windows. */
const STARTS = new Set(['cffaedfe', 'cefaedfe', 'feedfacf', 'feedface', 'cafebabe', 'cafebabf', 'bebafeca', 'bfbafeca', '7f454c46'])
const isProgram = (bytes) => STARTS.has(bytes.toString('hex', 0, 4)) || bytes.toString('latin1', 0, 2) === 'MZ'
const notNamed = (path) => `${path} is a program, and fork/handover.json does not name it as one`
const hidden = (rules, path, yes) => yes && !rules.programs.map(pattern).some((rule) => rule.test(path))
function checkProgram(rules, path, yes) {
  if (hidden(rules, path, yes)) throw new Error(notNamed(path))
}
/** All of them at once, so one run is enough to see what the list lacks. */
function stop(problems) {
  if (problems.length) throw new Error([...problems.slice(0, 40), ...(problems.length > 40 ? [`and ${problems.length - 40} more`] : [])].join('\n'))
}

/** Says what is wrong with a list, in one sentence, before anything is written. */
function check(rules, list) {
  const allowed = [...rules.files, ...rules.programs].map(pattern)
  const taken = new Set()
  const folders = new Set()
  const problems = []
  const same = (path) => path.normalize('NFC').toLowerCase()
  for (const { path, mode, size, sum: wanted, link } of list) {
    const strange = new Error(`${JSON.stringify(path)} leads outside or has a strange name`)
    if (!plain(path)) throw strange
    if (link !== undefined) {
      // Steps up come first, so no step leads through another link and out again.
      const rest = String(link).replace(/^(\.\.\/)+/, '')
      if (!plain(rest) || !rules.folders.some((folder) => below(folder, path) && posix.join(posix.dirname(path), link).startsWith(`${folder}/`))) throw strange
    } else if (![0o644, 0o755].includes(mode) || !Number.isSafeInteger(size) || size < 0 || !/^[0-9a-f]{64}$/.test(wanted)) throw new Error(`${path} has no right entry in the list`)
    if (taken.has(same(path)) || folders.has(same(path))) throw new Error(`${path} stands there twice`)
    taken.add(same(path))
    for (let up = posix.dirname(path); up !== '.'; up = posix.dirname(up)) {
      if (taken.has(same(up))) throw new Error(`${path} stands there twice, once as a folder`)
      folders.add(same(up))
    }
    if (!rules.folders.some((folder) => below(folder, path)) || !allowed.some((rule) => rule.test(path))) problems.push(`${path} is not in fork/handover.json, so it does not go to another job`)
    else if (hidden(rules, path, mode === 0o755)) problems.push(notNamed(path))
  }
  return problems
}

function files(root, path) {
  const entry = lstatSync(join(root, path))
  if (!entry.isDirectory()) return [[path, entry]]
  return readdirSync(join(root, path)).sort().flatMap((name) => files(root, `${path}/${name}`))
}

function give(rules, root, box) {
  for (const folder of rules.folders) if (!existsSync(join(root, folder))) throw new Error(`${folder} is missing, so the job before did not build it`)
  const found = rules.folders.flatMap((folder) => files(root, folder))
  const list = found.map(([path, entry]) => {
    if (entry.isSymbolicLink()) return { path, link: readlinkSync(join(root, path)) }
    if (!entry.isFile()) throw new Error(`${path} is no file`)
    return { path, mode: entry.mode & 0o111 ? 0o755 : 0o644, size: entry.size, sum: '0'.repeat(64) }
  })
  const problems = check(rules, list)
  for (const { path, link } of list) {
    if (link !== undefined || problems.some((one) => one.startsWith(`${path} `))) continue
    const start = Buffer.alloc(4)
    const file = openSync(join(root, path), 'r')
    readSync(file, start, 0, 4, 0)
    closeSync(file)
    if (hidden(rules, path, isProgram(start))) problems.push(notNamed(path))
  }
  stop(problems)
  mkdirSync(box, { recursive: true })
  const whole = createHash('sha256')
  const out = openSync(join(box, 'files'), 'wx')
  for (const entry of list) {
    if (entry.link !== undefined) continue
    const bytes = readFileSync(join(root, entry.path))
    for (let at = 0; at < bytes.length;) at += writeSync(out, bytes, at)
    whole.update(bytes)
    entry.size = bytes.length
    entry.sum = sum(bytes)
  }
  closeSync(out)
  const text = `${list.map((entry) => JSON.stringify(entry)).join('\n')}\n`
  writeFileSync(join(box, 'list'), text, { flag: 'wx' })
  console.log(`files=${whole.digest('hex')}\nlist=${sum(text)}`)
  console.error(`${list.length} files given`)
}

async function take(rules, box, root, wanted) {
  for (const name of ['files', 'list']) if (!existsSync(join(box, name))) throw new Error('the handover of the job before is not there, run the whole workflow again')
  const changed = new Error('the handover is not the one that the job before made, run the whole workflow again')
  const text = readFileSync(join(box, 'list'))
  const whole = createHash('sha256')
  for await (const part of createReadStream(join(box, 'files'))) whole.update(part)
  if (whole.digest('hex') !== wanted[0] || sum(text) !== wanted[1]) throw changed
  const list = text.toString('utf8').trim().split('\n').map((line) => JSON.parse(line))
  stop(check(rules, list))
  for (const folder of rules.folders) if (existsSync(join(root, folder))) throw new Error(`${folder} is there already, so the handover would mix with it`)
  mkdirSync(root, { recursive: true })
  const stage = mkdtempSync(join(root, '.handover-'))
  const from = openSync(join(box, 'files'), 'r')
  try {
    let at = 0
    for (const entry of list.filter((one) => one.link === undefined)) {
      const bytes = Buffer.alloc(Math.min(entry.size, statSync(join(box, 'files')).size - at))
      for (let done = 0; done < bytes.length;) done += readSync(from, bytes, done, bytes.length - done, at + done)
      at += bytes.length
      if (bytes.length !== entry.size || sum(bytes) !== entry.sum) throw new Error(`${entry.path} is not the file of the list`)
      checkProgram(rules, entry.path, isProgram(bytes))
      mkdirSync(dirname(join(stage, entry.path)), { recursive: true })
      writeFileSync(join(stage, entry.path), bytes, { flag: 'wx', mode: entry.mode })
    }
    if (at !== statSync(join(box, 'files')).size) throw new Error('the handover holds more than its list')
    for (const entry of list.filter((one) => one.link !== undefined)) {
      mkdirSync(dirname(join(stage, entry.path)), { recursive: true })
      symlinkSync(entry.link, join(stage, entry.path))
    }
    for (const folder of rules.folders) {
      mkdirSync(dirname(join(root, folder)), { recursive: true })
      renameSync(join(stage, folder), join(root, folder))
    }
  } finally {
    closeSync(from)
    rmSync(stage, { recursive: true, force: true })
  }
  console.log(`${list.length} files taken`)
}

try {
  const [what, name, from, to, ...wanted] = process.argv.slice(2)
  const rules = ALL[name]
  if (!rules || !from || !to || !(what === 'give' ? wanted.length === 0 : what === 'take' && wanted.length === 2 && wanted.every((one) => /^[0-9a-f]{64}$/.test(one)))) {
    throw new Error('usage: node fork/handover.mjs give <name> <folder> <box> | take <name> <box> <folder> <files sum> <list sum>')
  }
  if (what === 'give') give(rules, resolve(from), resolve(to))
  else await take(rules, resolve(from), resolve(to), wanted)
} catch (error) {
  console.error(error.message)
  process.exitCode = 1
}
