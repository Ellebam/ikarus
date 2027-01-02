// Picks the places between two releases that somebody has to read before anything of the newer one runs:
//   node fork/pick.mjs <repository> <older> <newer> <new file>
// It only reads text through Git. The file gets the picked pieces with a fingerprint. What nobody can read stops it with one sentence.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path/posix'
import { argv, env, exit } from 'node:process'
import { pathToFileURL } from 'node:url'

const AROUND = 6
/** A longer line was written by a machine, and nobody reads it. In a patch that starts earlier, because nobody writes long lines there. */
const LONG = { patch: 1000, other: 5000 }
const LOCK = /(^|\/)(pnpm-lock\.yaml|Cargo\.lock)$/
const PATCH = /\.patch$/
// These belong to the build or start by themselves, so each changed line counts.
const ALWAYS = new RegExp(
  [
    String.raw`(^|/)(package\.json|\.npmrc|\.pnpmfile\.cjs|pnpmfile\.cjs|pnpm-workspace\.yaml|binding\.gyp|build\.rs|Cargo\.toml|rust-toolchain(\.toml)?)$`,
    String.raw`(^|/)(patches|\.cargo)/`,
    String.raw`^(config/(scripts|electron-builder)|resources/(darwin|linux|win32))/`,
    String.raw`\.(sh|ps1|entitlements|plist)$`
  ].join('|')
)
const LEFT_SCRIPTS = /^config\/scripts\/(performance|diagnostics|ci|workflow|component-fixtures|windows-apphang-repro)\//
// What never gets into the program that we build, and lists without a program. The first ones count also beside the build scripts.
// A test looks whether the real release uses code from there, and a new line that does is picked as `left`.
const LISTS = [
  ['lists and measurements', /\.order$|(^|\/)(ci-shard-timings\.json|reliability-gates[^/]*|locale-[^/]*\.json)$/],
  ['checks that no build of ours starts', LEFT_SCRIPTS],
  ['texts and languages', /\.mdx?$/],
  ['tests', /\.(test|spec|fixture|bench)(-[\w-]+)?\.|(^|\/)(__tests__|__fixtures__)\/|^(mobile\/)?tests\//]
]
const LEFT = [
  ['texts and languages', /^docs\/|(^|\/)(i18n|locales)\/.*\.json$/],
  ['lists and measurements', /^(benchmarks?|reliability)\//],
  ['pictures, sounds and styles', /\.(png|svg|ico|icns|car|jpe?g|gif|webp|webm|mp4|mp3|wav|woff2?|ttf|css|snap)$/],
  ['jobs of Orca at GitHub', /^\.github\/(?!scripts\/)/],
  ['parts that we do not build', /^(cloud\/(?!packages\/)|examples\/)/]
]
const WORDS = {
  program: /\b(spawn|spawnSync|execFile|execFileSync|execSync|fork|utilityProcess|shell: true|osascript|powershell)\b|child_process/i,
  outside: /https?:\/\/(?!localhost|127\.)|\bfetch\(|\bnet\.(request|connect|createServer)|\.listen\(|new WebSocket|createServer\(/,
  code: /\beval\(|new Function\(|\bvm\.|executeJavaScript|import\((?!['"])|dlopen|createRequire/,
  secret: /secret|password|credential|keychain|safeStorage|apiKey|api_key|(access|refresh|auth|bearer|owner)_?token|private_?key/i,
  rights: /permission|approv|sandbox|trust(ed)?\b|bypass|dangerous|allow(ed)?(List|Origin|Tools)|contextIsolation|nodeIntegration|webSecurity|isPersonCaller|isAgentRpcCaller/i,
  sends: /telemetry|analytics|posthog|sentry|upload|autoUpdate|auto_?update|updater/i,
  remove: /\brm(Sync)?\(|unlink(Sync)?\(|rmdir|force: true|--force|reset --hard/,
  on: /\b(byDefault|default\w*|\w*Enabled)\b\s*[:=]\s*true\b|DefaultedOn|hostSwitch\(true/,
  env: /process\.env(\.|\[)[^=]*[^=!]=[^=]|\benv\.[A-Z_]+ = /,
  // A person does not see these, and they can turn the order of a line around.
  hidden: /[^\P{C}\t]|[\p{Zl}\p{Zp}]/u
}
// Nothing runs on such a line: a comment to its end, or an import that only takes names.
const QUIET = /^\s*(\/\/|\*(?!\/|.*\*\/)|\/\*(?!.*\*\/.*\S)|import\s[\w\s{},*$]*\sfrom\s+(['"])[^'"]*\2;?\s*$)|^\s*$/

const show = (text) => text.replace(/[^\P{C}\t\n]|[\p{Zl}\p{Zp}]/gu, (sign) => `<U+${sign.codePointAt(0).toString(16).toUpperCase().padStart(4, '0')}>`)
const named = (path) => show(path).replaceAll('\n', '<U+000A>').replaceAll('\t', '<U+0009>')

function git(repository, ...args) {
  // Neither the settings of this computer nor a rule file of the release decide what is shown.
  const closed = { ...env, GIT_CONFIG_NOSYSTEM: '1', GIT_CONFIG_GLOBAL: '/dev/null', GIT_NO_REPLACE_OBJECTS: '1', LC_ALL: 'C' }
  return execFileSync('git', ['-C', repository, '-c', 'core.attributesFile=/dev/null', ...args], { encoding: 'utf8', env: closed, maxBuffer: 2 ** 30, stdio: ['ignore', 'pipe', 'pipe'] })
}

/** Each changed file with its difference. The names come from a list of their own, because a file can hold lines that look like a name. */
function changes(repository, older, newer) {
  const how = ['-M', '-l0', '--no-ext-diff', '--no-textconv', '--no-color', '--full-index']
  const list = git(repository, 'diff', '--raw', '-z', ...how, older, newer).split('\0').slice(0, -1)
  const files = []
  while (list.length) {
    const [before, after, , , status] = list.shift().slice(1).split(' ')
    const from = list.shift()
    const path = /^[RC]/.test(status) ? list.shift() : from
    const file = { path, from, before, after, text: '' }
    // A file that turns into a link stands there twice.
    files.push(...(status === 'T' ? [file, { ...file }] : [file]))
  }
  const text = git(repository, 'diff', '--text', `-U${AROUND}`, '--inter-hunk-context=0', '--diff-algorithm=histogram', '--src-prefix=a/', '--dst-prefix=b/', ...how, older, newer)
  const parts = `\n${text}`.split('\ndiff --git ').slice(1)
  if (parts.length !== files.length) throw new Error(`Git names ${files.length} changed files and shows ${parts.length}, so nothing was picked`)
  files.forEach((file, n) => (file.text = parts[n]))
  return files
}

/** The packages of a list: name and version, with what makes the content sure. */
function packages(repository, release, path) {
  let text
  try {
    text = git(repository, 'show', `${release}:${path}`)
  } catch {
    return new Map()
  }
  const found = path.endsWith('Cargo.lock')
    ? [...text.matchAll(/^\[\[package\]\]\nname = "(.*)"\nversion = "(.*)"\n((?:.+\n)*)/gm)].map(([, name, version, more]) => [`${name}@${version}`, more.match(/^(source|checksum) = .*$/gm)?.join(' ') ?? 'of the release itself'])
    : [...text.matchAll(/^ {2}'?([^\s'].*?@[^\s']+?)'?:\n {4}resolution: (.*)$/gm)].map(([, name, sure]) => [name, sure])
  return new Map(found)
}

function news(repository, older, newer, path) {
  const before = packages(repository, older, path)
  const after = packages(repository, newer, path)
  const nameOf = (one) => one.slice(0, one.lastIndexOf('@'))
  const known = new Set([...before.keys()].map(nameOf))
  const lines = []
  for (const [one, sure] of after) {
    const sound = /^\{integrity: sha512-[\w+/]+=*\}$|^source = "registry\+https:\/\/github\.com\/rust-lang\/crates\.io-index" checksum = "[0-9a-f]{64}"$/.test(sure)
    const what = before.has(one) ? (before.get(one) === sure ? null : 'same version, other content') : known.has(nameOf(one)) ? 'other version' : 'new package'
    if (what) lines.push(`${what}: ${one}${sound ? '' : ` from ${sure}`}`)
  }
  return lines.sort()
}

/** Why nobody looks at a file, or nothing. */
export const why = (path) => [...LISTS, ...(ALWAYS.test(path) ? [] : LEFT)].find(([, rule]) => rule.test(path))?.[0]

/** The left-out programs that a text takes something from. */
export const takes = (path, text) =>
  [...text.matchAll(/['"`](\.{1,2}\/|@\/)([^'"`\n]+)['"`]/g)]
    .map(([, start, to]) => (start === '@/' ? join(path.startsWith('mobile/') ? 'mobile/src' : 'src/renderer/src', to) : join(dirname(path), start + to)))
    .map((to) => (/\.[cm]?[jt]sx?$/.test(to) ? to : /\.(json|md|svg|png|css)$/.test(to) ? '' : `${to}.ts`))
    .filter((to) => to && why(to))

export function pick(repository, older, newer) {
  const [from, to] = [older, newer].map((name) => git(repository, 'rev-parse', '--verify', '--end-of-options', `${name}^{commit}`).trim())
  const files = changes(repository, from, to)
  const left = {}
  const unread = new Set()
  const pieces = []
  const looked = files.filter(({ path }) => {
    const reason = why(path)
    if (reason) left[reason] = (left[reason] ?? 0) + 1
    return !reason
  })
  // A line that only moved is no news. Lines of files that nobody looks at do not count as moved.
  const gone = new Set()
  const came = new Set()
  for (const { path, text } of looked) {
    if (LOCK.test(path)) continue
    for (const line of text.split('\n')) (line[0] === '-' ? gone : line[0] === '+' ? came : new Set()).add(line.slice(1).trim())
  }
  for (const { path, from: old, before, after, text } of looked) {
    const add = (kinds, line, piece) => pieces.push({ path: named(path), ...(old === path ? {} : { from: named(old) }), line, kinds, text: show(piece) })
    if (LOCK.test(path)) {
      const lines = news(repository, from, to, path)
      if (lines.length) add(['packages'], 0, lines.join('\n'))
      continue
    }
    if (text.includes('\0')) {
      unread.add(`${named(path)} is no text`)
      continue
    }
    if (/^1[26]0000$/.test(after)) add(['link'], 0, text.split('\n@@ ').slice(1).join('\n'))
    else if (after === '100755' && before !== after) add(['program'], 0, 'This file may be started now.')
    const always = ALWAYS.test(path)
    const long = PATCH.test(path) ? LONG.patch : LONG.other
    for (const hunk of `\n${text}`.split('\n@@ ').slice(1)) {
      const lines = hunk.split('\n')
      const keep = new Set()
      const kinds = new Set()
      lines.forEach((line, n) => {
        if (n === 0 || !/^[-+]/.test(line)) return
        const bare = line.slice(1)
        if ((line[0] === '+' ? gone : came).has(bare.trim())) return
        const found = Object.keys(WORDS).filter((kind) => WORDS[kind].test(bare.replace(/\r$/, '')))
        if (line[0] === '+' && takes(path, bare).length) found.push('left')
        if (QUIET.test(bare) && !found.includes('hidden') && !found.includes('left')) return
        if (always) found.push('build')
        if (!found.length) return
        if (line.length > long) {
          if (line[0] === '+') unread.add(`${named(path)} holds text that a machine wrote`)
          return
        }
        found.forEach((kind) => kinds.add(kind))
        for (let near = Math.max(1, n - AROUND); near <= n + AROUND && near < lines.length; near++) keep.add(near)
      })
      if (!keep.size) continue
      const kept = [...keep].sort((a, b) => a - b)
      const shown = kept.map((n, i) => (i && kept[i - 1] !== n - 1 ? '...\n' : '') + (lines[n].length > long ? `${lines[n].slice(0, 80)} (a long line, cut here)` : lines[n]))
      add([...kinds].sort(), Number(/\+(\d+)/.exec(lines[0])[1]), shown.join('\n'))
    }
  }
  const list = { older: from, newer: to, pieces }
  return { ...list, fingerprint: createHash('sha256').update(JSON.stringify(list)).digest('hex'), files: files.length, left, unread: [...unread].sort() }
}

if (argv[1] && import.meta.url === pathToFileURL(argv[1]).href) {
  const [repository, older, newer, file, ...more] = argv.slice(2)
  try {
    if (!file || more.length) throw new Error('usage: node fork/pick.mjs <repository> <older> <newer> <new file>')
    const { unread, left, files, ...list } = pick(repository, older, newer)
    console.log(`${files} changed files, left out: ${Object.entries(left).map(([why, count]) => `${count} ${why}`).join(', ') || 'none'}`)
    if (unread.length) throw new Error(`Nobody can read this, so the update stops: ${unread.join(', ')}`)
    writeFileSync(file, `${JSON.stringify(list, null, 1)}\n`, { flag: 'wx' })
    console.log(`${list.pieces.length} places to read, fingerprint ${list.fingerprint}`)
  } catch (error) {
    console.error(error.stderr?.toString().trim().split('\n').at(-1) || error.message)
    exit(1)
  }
}
