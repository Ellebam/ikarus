// Takes the release of Orca out of this repository and says what a build was made of.
//   node fork/source.mjs out <new folder>   the files of orca/ as the last commit holds them, never as they lie on the disk
//   node fork/source.mjs values             the release, its tree, our commit and our changes, as JSON
// Nothing is fetched. The new folder is a Git checkout of its own that borrows the objects of this repository.
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const fork = dirname(fileURLToPath(import.meta.url))
const root = dirname(fork)

// Own settings of a person or of GitHub must not change what comes out. A missing object is an error and never a download.
const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('GIT_')))
Object.assign(env, { GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1', GIT_NO_LAZY_FETCH: '1', GIT_OPTIONAL_LOCKS: '0', LC_ALL: 'C' })

function git(folder, args, more = {}) {
  try {
    return execFileSync('git', ['-C', folder, ...args], { encoding: 'utf8', env: { ...env, ...more }, maxBuffer: 1e8, stdio: ['ignore', 'pipe', 'pipe'] }).trimEnd()
  } catch (error) {
    throw new Error(`git ${args[0]} failed: ${error.stderr?.trim().split('\n')[0] || error.message}`)
  }
}

/** What orca.lock says, after a look that the last commit and fork/brand.json say the same. */
function release() {
  const text = git(root, ['show', 'HEAD:orca.lock'])
  const lock = Object.fromEntries([...text.matchAll(/^(\w+) = "([^"]*)"$/gm)].map(([, key, value]) => [key, value]))
  for (const key of ['commit', 'tree']) {
    if (!/^[0-9a-f]{40}$/.test(lock[key] ?? '')) throw new Error(`orca.lock names no ${key}`)
  }
  if (!lock.release || !lock.date) throw new Error('orca.lock names no release or no date')
  const there = git(root, ['rev-parse', 'HEAD:orca'])
  if (there !== lock.tree) throw new Error(`orca/ is not ${lock.release} any more: its tree is ${there}, and orca.lock names ${lock.tree}`)
  const { base } = JSON.parse(readFileSync(join(fork, 'brand.json'), 'utf8'))
  if (base.tag !== lock.release || base.commit !== lock.commit) {
    throw new Error(`fork/brand.json names ${base.tag} at ${base.commit}, and orca.lock names ${lock.release} at ${lock.commit}`)
  }
  return lock
}

function values() {
  const lock = release()
  // One name for each line, as it is, also with a space or an umlaut. Ignored files count, because apply.mjs puts them in too.
  const open = git(root, ['status', '--porcelain=v1', '-z', '--no-renames', '--untracked-files=all', '--ignored', '--', 'fork'])
  return {
    release: lock.release,
    releaseCommit: lock.commit,
    tree: lock.tree,
    commit: git(root, ['rev-parse', 'HEAD']),
    changes: git(root, ['rev-parse', 'HEAD:fork']),
    open: open.split('\0').filter(Boolean).map((line) => line.slice(3)).sort()
  }
}

function out(folder) {
  const lock = release()
  if (existsSync(folder) && readdirSync(folder).length > 0) throw new Error(`${folder} is not empty`)
  const objects = git(root, ['rev-parse', '--path-format=absolute', '--git-path', 'objects'])
  mkdirSync(folder, { recursive: true })
  try {
    git(folder, ['init', '-q', '--template=', '-b', 'release'])
    writeFileSync(join(folder, '.git/objects/info/alternates'), `${objects}\n`)
    // The commit of the makers is not in this repository, so this one stands in for it. It is the same on every computer.
    const who = { NAME: 'orca.lock', EMAIL: 'orca.lock', DATE: lock.date }
    const names = Object.fromEntries(['AUTHOR', 'COMMITTER'].flatMap((role) => Object.entries(who).map(([key, value]) => [`GIT_${role}_${key}`, value])))
    const commit = git(folder, ['commit-tree', lock.tree, '-m', `${lock.release} of Orca, taken from orca/`], names)
    git(folder, ['checkout', '-q', '--detach', commit])
    // Git ends with 0 here also when it could not write a file, for example in a clone without the files of orca/.
    const wrong = git(folder, ['status', '--porcelain=v1', '-z', '--no-renames']).split('\0').filter(Boolean)
    if (wrong.length > 0) throw new Error(`${wrong.length} files of orca/ could not be written, such as ${wrong[0].slice(3)}. Does this clone hold the folder orca?`)
  } catch (error) {
    rmSync(folder, { recursive: true, force: true })
    throw error
  }
  console.log(`${lock.release} is ${lock.commit}, taken from orca/`)
}

try {
  const [command, folder, ...rest] = process.argv.slice(2)
  if (command === 'values' && !folder) console.log(JSON.stringify(values(), null, 2))
  else if (command === 'out' && folder && rest.length === 0) out(resolve(folder))
  else throw new Error('usage: node fork/source.mjs out <new folder>, or node fork/source.mjs values')
} catch (error) {
  console.error(error.message)
  process.exitCode = 1
}
