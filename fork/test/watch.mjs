// Reads what a program opened for writing, made, renamed or removed, and says to whom each place belongs.
import { lstatSync, readdirSync, readFileSync, readlinkSync } from 'node:fs'
import path from 'node:path'

const CALLS =
  'execve,open,openat,openat2,creat,rename,renameat,renameat2,link,linkat,symlink,symlinkat,unlink,unlinkat,mkdir,mkdirat,rmdir,' +
  'chdir,fchdir,clone,clone3,fork,vfork,mknod,mknodat,chmod,fchmod,fchmodat,chown,fchown,lchown,fchownat,utimensat,utime,utimes,futimesat,truncate,ftruncate,fallocate,setxattr,lsetxattr,fsetxattr,removexattr,lremovexattr,fremovexattr,bind'

// The filter in the kernel stops a program only at these calls. Without it each call stops, and the app finds its agents too late.
export const traced = (out) => ['strace', '--seccomp-bpf', '-ff', '-y', '-qq', '-s', '4096', '-e', `trace=${CALLS}`, '-e', 'signal=none', '-o', out]

const text = (quoted) => JSON.parse(`"${quoted.replace(/\\([0-7]{1,3})/g, (_, n) => String.fromCharCode(parseInt(n, 8)))}"`)

/** One line of strace: the places it changed, or nothing when it only read or failed. */
export function places(line, cwd = '/?') {
  const call = /^(\w+)\(/.exec(line)?.[1]
  if (!call || /^(execve|connect|send(to|mmsg)|f?chdir|clone3?|v?fork)$/.test(call) || / = -1 E[A-Z]+/.test(line) || / = \?$/.test(line)) return []
  if (/^(open|creat)/.test(call)) {
    if (call !== 'creat' && !/O_WRONLY|O_RDWR|O_CREAT|O_TRUNC/.test(line)) return []
    const opened = / = \d+<(.*)>$/.exec(line)?.[1]
    return opened ? [opened] : []
  }
  if (call === 'bind') {
    const socket = /sun_path="((?:[^"\\]|\\.)*)"/.exec(line)?.[1]
    return socket ? [path.resolve(cwd, text(socket))] : []
  }
  if (/^f(chmod|chown|truncate|allocate|setxattr|removexattr)$/.test(call) || /^(utimensat|futimesat)\(\d+<[^>]*>, NULL/.test(line)) {
    const handle = /^\w+\(\d+<([^>]*)>/.exec(line)?.[1]
    return handle ? [handle] : []
  }
  const found = []
  const argument = /(?:(?:AT_FDCWD|\d+)<([^>]*)>, )?"((?:[^"\\]|\\.)*)"/g
  for (const [, folder, name] of line.matchAll(argument)) {
    if (/xattr$/.test(call) && found.length) break
    found.push(path.resolve(folder ?? cwd, text(name)))
  }
  // The first text of a symlink is only what it says, not a place it changes.
  return call.startsWith('symlink') ? found.slice(1) : found
}

/** The names in the questions that one record of the system shows. Each holds twelve bytes, and then the parts of the name with their lengths. */
export function askedIn(record) {
  const found = []
  const letters = { n: 10, t: 9, r: 13, v: 11, f: 12 }
  for (const line of record.split('\n')) {
    if (!/^send(to|mmsg)\(/.test(line)) continue
    for (const [, said] of line.matchAll(/"((?:[^"\\]|\\.)*)"/g)) {
      const bytes = [...said.matchAll(/\\([0-7]{1,3})|\\(.)|(.)/gs)].map(([, number, escaped, plain]) => (number ? parseInt(number, 8) : escaped ? (letters[escaped] ?? escaped.charCodeAt(0)) : plain.charCodeAt(0)))
      if (bytes.length < 17 || (bytes[2] & 0xf8) !== 0 || bytes[4] !== 0 || bytes[5] !== 1) continue
      const parts = []
      let at = 12
      for (; bytes[at] && at + bytes[at] < bytes.length; at += bytes[at] + 1) parts.push(String.fromCharCode(...bytes.slice(at + 1, at + 1 + bytes[at])))
      // After the name come its end, a kind and a class of two bytes each.
      if (parts.length && bytes[at] === 0 && bytes[at + 3] === 0 && bytes[at + 4] === 1) found.push(parts.join('.').toLowerCase())
    }
  }
  return found
}

/** Goes through every process from its parent down, because a relative name needs the folder it stood in. What a program in byRight does below its folders, and what it starts does there, is not judged. */
export function readWatch(prefix, home, byRight) {
  const folder = path.dirname(prefix)
  const files = new Map()
  for (const name of readdirSync(folder)) {
    if (name.startsWith(`${path.basename(prefix)}.`)) files.set(name.split('.').at(-1), readFileSync(path.join(folder, name), 'utf8').split('\n'))
  }
  const programs = new Set()
  const changed = new Map()
  const links = new Map()
  const made = new Set()
  const follow = (pid, from, free = false) => {
    const lines = files.get(pid)
    files.delete(pid)
    let cwd = from
    for (const line of lines) {
      const program = /^execve\("([^"]*)".* = 0$/.exec(line)?.[1]
      if (program) programs.add(program)
      if (program && byRight?.programs.test(program)) free = true
      const went = /^chdir\("((?:[^"\\]|\\.)*)"\) += 0$/.exec(line)?.[1] ?? /^fchdir\(\d+<(.*)>\) += 0$/.exec(line)?.[1]
      if (went !== undefined) cwd = path.resolve(cwd, text(went))
      const child = /^(?:clone3?|v?fork)\(.* = (\d+)/.exec(line)?.[1]
      if (child && files.has(child)) follow(child, cwd, free)
      for (const place of places(line, cwd)) {
        if (free && byRight.folders.some((folder) => place.startsWith(`${folder}/`))) continue
        if (/^mkdir|O_EXCL/.test(line)) made.add(place)
        if (!changed.has(place)) changed.set(place, line)
      }
      const target = /^symlink(?:at)?\("((?:[^"\\]|\\.)*)"/.exec(line)?.[1]
      const [place] = target ? places(line, cwd) : []
      if (place) links.set(place, path.resolve(path.dirname(place), text(target)))
    }
  }
  const children = new Set([...files.values()].flatMap((lines) => lines.flatMap((l) => /^(?:clone3?|v?fork)\(.* = (\d+)/.exec(l)?.[1] ?? [])))
  const roots = [...files.keys()].filter((pid) => !children.has(pid))
  for (const pid of roots) follow(pid, home)
  return { programs, changed, links, made, lost: files.size }
}

const linkOnDisk = (place) => {
  try {
    return lstatSync(place).isSymbolicLink() ? path.resolve(path.dirname(place), readlinkSync(place)) : undefined
  } catch {
    return undefined
  }
}
/** Every name that a place has on its way through links, also through ones that were made in the watch and are gone. */
export function names(place, links = new Map()) {
  const found = [place]
  for (let at = 0; at < found.length && found.length < 40; at++) {
    const steps = found[at].split('/')
    for (let n = 2; n <= steps.length; n++) {
      const here = steps.slice(0, n).join('/')
      for (const target of new Set([links.get(here), linkOnDisk(here)])) {
        const next = target && path.join(target, ...steps.slice(n))
        if (next && !found.includes(next)) found.push(next)
      }
    }
  }
  return found
}

/** own, orca, shared (files of the agents that both apps use), throwaway, desktop, or other. */
export function owner(place, { home, uid }) {
  const below = (folder) => place === folder || place.startsWith(`${folder}/`)
  const mine = ['.config/ikarus-desktop', '.local/share/ikarus-desktop', '.cache/ikarus-desktop', '.ikarus', 'ikarus', 'work', 'seen']
  const orcas = ['.config/orca', '.config/Orca', '.config/orca-dev', '.local/share/orca', '.local/share/Orca', '.orca', '.orca-remote', 'orca', 'theirs']
  const agents = ['.claude', '.codex', '.config/opencode', '.local/share/opencode', '.gemini', '.agents', '.local/bin']
  if (/^\/(dev|proc|sys)\//.test(place) || /^(pipe|socket|anon_inode|\/memfd):/.test(place)) return 'own'
  if (mine.some((name) => below(path.join(home, name))) || below(`/tmp/.ikarus-daemon-${uid}`)) return 'own'
  if (orcas.some((name) => below(path.join(home, name))) || below(`/tmp/.orca-daemon-${uid}`)) return 'orca'
  if (place.startsWith(path.join(home, '.claude.json'))) return 'shared'
  if (agents.some((name) => below(path.join(home, name)))) return 'shared'
  if (/^\/tmp\/ikarus-/.test(place)) return 'own'
  // A new name with six random letters can never be one that Orca uses. The last two come from the browser engine.
  if (/^\/tmp\/([\w.-]+-|\.org\.chromium\.Chromium\.|scoped_dir)[A-Za-z0-9]{6}(\/|$)/.test(place)) return 'throwaway'
  // The desktop library of every window program keeps its two byte mark here.
  if (below(path.join(home, '.cache/dconf')) || place === path.join(home, '.cache')) return 'desktop'
  return 'other'
}
